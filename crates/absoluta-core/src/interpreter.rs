use crate::checker::{CheckedExpr, CheckedExprKind, CheckedProgram, CheckedStmt, CheckedStmtKind};
use crate::diag::{Diagnostic, DiagnosticCode};
use crate::intent::Builtin;
use crate::resolve::{AssignmentKind, SlotId};
use crate::source::Span;
use crate::syntax::BinaryOp;
use crate::value::Value;

pub trait RuntimeHost {
    fn emit_output(&mut self, text: &str) -> Result<(), String>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeLimits {
    pub max_steps: usize,
    pub max_text_bytes: usize,
    pub max_total_text_bytes: usize,
    pub max_output_bytes: usize,
}

impl Default for RuntimeLimits {
    fn default() -> Self {
        Self {
            max_steps: 500_000,
            max_text_bytes: 1024 * 1024,
            max_total_text_bytes: 8 * 1024 * 1024,
            max_output_bytes: 1024 * 1024,
        }
    }
}

struct Interpreter<'a, H: RuntimeHost> {
    host: &'a mut H,
    slots: Vec<Value>,
    limits: RuntimeLimits,
    remaining_steps: usize,
    remaining_text_bytes: usize,
    remaining_output_bytes: usize,
}

pub fn run_program(
    program: &CheckedProgram,
    host: &mut impl RuntimeHost,
    limits: RuntimeLimits,
) -> Result<(), Diagnostic> {
    let mut slots = Vec::new();

    slots
        .try_reserve_exact(program.slot_types().len())
        .map_err(|_| limit_error("unable to allocate variable slots", None))?;

    let mut interpreter = Interpreter {
        host,
        slots,
        limits,
        remaining_steps: limits.max_steps,
        remaining_text_bytes: limits.max_total_text_bytes,
        remaining_output_bytes: limits.max_output_bytes,
    };

    for statement in program.statements() {
        interpreter.statement(statement)?;
    }

    Ok(())
}

impl<H: RuntimeHost> Interpreter<'_, H> {
    fn statement(&mut self, statement: &CheckedStmt) -> Result<(), Diagnostic> {
        self.step(statement.span)?;

        match &statement.kind {
            CheckedStmtKind::Assignment {
                slot,
                action,
                name_span,
                value,
            } => {
                let value = self.expression(value)?;

                if matches!(value, Value::Unit) {
                    return Err(internal_error("cannot store Unit", *name_span));
                }

                match action {
                    AssignmentKind::Create => {
                        if slot.index() != self.slots.len() {
                            return Err(internal_error("invalid slot creation", *name_span));
                        }

                        self.slots.push(value);
                    }

                    AssignmentKind::Update => {
                        let current = self
                            .slots
                            .get_mut(slot.index())
                            .ok_or_else(|| internal_error("invalid slot update", *name_span))?;

                        if current.ty() != value.ty() {
                            return Err(internal_error("runtime slot type mismatch", *name_span));
                        }

                        *current = value;
                    }
                }
            }

            CheckedStmtKind::Call(expression) => {
                self.expression(expression)?;
            }
        }

        Ok(())
    }

    fn expression(&mut self, expression: &CheckedExpr) -> Result<Value, Diagnostic> {
        let span = expression.span;

        self.step(span)?;

        let result = match &expression.kind {
            CheckedExprKind::Integer(value) => Value::Int(*value),

            CheckedExprKind::Text(value) => materialize_text(
                value,
                self.limits.max_text_bytes,
                &mut self.remaining_text_bytes,
                span,
            )?,

            CheckedExprKind::Bool(value) => Value::Bool(*value),

            CheckedExprKind::Variable(slot) => self.read_slot(*slot, span)?,

            CheckedExprKind::Unary { op, operand } => {
                let operand = self.expression(operand)?;

                operand.unary(*op, span)?
            }

            CheckedExprKind::Binary { op, left, right } => {
                let left = self.expression(left)?;
                let right = self.expression(right)?;

                if let (BinaryOp::Add, Value::Text(left_text), Value::Text(right_text)) =
                    (*op, &left, &right)
                {
                    let length = left_text
                        .len()
                        .checked_add(right_text.len())
                        .ok_or_else(|| limit_error("text size overflow", Some(span)))?;

                    charge_text(
                        length,
                        self.limits.max_text_bytes,
                        &mut self.remaining_text_bytes,
                        span,
                    )?;
                }

                left.binary(*op, right, span, self.limits.max_text_bytes)?
            }

            CheckedExprKind::Call { callee, args } => match callee {
                Builtin::Show => {
                    let [argument] = args.as_slice() else {
                        return Err(internal_error("invalid checked show signature", span));
                    };

                    let value = self.expression(argument)?;

                    self.emit(value, span)?;

                    Value::Unit
                }
            },
        };

        if result.ty() != expression.ty {
            return Err(internal_error("runtime expression type mismatch", span));
        }

        Ok(result)
    }

    fn read_slot(&mut self, slot: SlotId, span: Span) -> Result<Value, Diagnostic> {
        let value = self
            .slots
            .get(slot.index())
            .ok_or_else(|| internal_error("invalid runtime slot", span))?;

        match value {
            Value::Int(value) => Ok(Value::Int(*value)),

            Value::Bool(value) => Ok(Value::Bool(*value)),

            Value::Text(value) => materialize_text(
                value,
                self.limits.max_text_bytes,
                &mut self.remaining_text_bytes,
                span,
            ),

            Value::Unit => Err(internal_error("invalid Unit variable", span)),
        }
    }

    fn emit(&mut self, value: Value, span: Span) -> Result<(), Diagnostic> {
        let mut text = match value {
            Value::Int(value) => value.to_string(),

            Value::Bool(value) => value.to_string(),

            Value::Text(value) => value,

            Value::Unit => {
                return Err(internal_error("cannot display Unit", span));
            }
        };

        let length = text
            .len()
            .checked_add(1)
            .ok_or_else(|| limit_error("output size overflow", Some(span)))?;

        charge(
            &mut self.remaining_output_bytes,
            length,
            "runtime output limit exceeded",
            span,
        )?;

        text.try_reserve_exact(1)
            .map_err(|_| limit_error("unable to allocate output", Some(span)))?;

        text.push('\n');

        self.host.emit_output(&text).map_err(|message| {
            Diagnostic::error(
                DiagnosticCode::InternalError,
                format!("output host failed: {message}"),
                Some(span),
            )
        })
    }

    fn step(&mut self, span: Span) -> Result<(), Diagnostic> {
        charge(
            &mut self.remaining_steps,
            1,
            "runtime execution step limit exceeded",
            span,
        )
    }
}

fn materialize_text(
    text: &str,
    max_text_bytes: usize,
    remaining: &mut usize,
    span: Span,
) -> Result<Value, Diagnostic> {
    charge_text(text.len(), max_text_bytes, remaining, span)?;

    let mut result = String::new();

    result
        .try_reserve_exact(text.len())
        .map_err(|_| limit_error("unable to allocate text", Some(span)))?;

    result.push_str(text);

    Ok(Value::Text(result))
}

fn charge_text(
    length: usize,
    max_text_bytes: usize,
    remaining: &mut usize,
    span: Span,
) -> Result<(), Diagnostic> {
    if length > max_text_bytes {
        return Err(limit_error("runtime text size limit exceeded", Some(span)));
    }

    charge(
        remaining,
        length,
        "runtime cumulative text budget exceeded",
        span,
    )
}

fn charge(
    remaining: &mut usize,
    amount: usize,
    message: &str,
    span: Span,
) -> Result<(), Diagnostic> {
    *remaining = remaining
        .checked_sub(amount)
        .ok_or_else(|| limit_error(message, Some(span)))?;

    Ok(())
}

fn limit_error(message: &str, span: Option<Span>) -> Diagnostic {
    Diagnostic::error(DiagnosticCode::RuntimeLimit, message, span)
}

fn internal_error(message: &str, span: Span) -> Diagnostic {
    Diagnostic::error(DiagnosticCode::InternalError, message, Some(span))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FileId, SourceFile, check_program, lower_program, parse_program, resolve_program};

    #[derive(Default)]
    struct SpyHost {
        output: String,
    }

    impl RuntimeHost for SpyHost {
        fn emit_output(&mut self, text: &str) -> Result<(), String> {
            self.output.push_str(text);

            Ok(())
        }
    }

    fn run(
        text: &str,
        host: &mut impl RuntimeHost,
        limits: RuntimeLimits,
    ) -> Result<(), Diagnostic> {
        let source = SourceFile::from_bytes(
            FileId::new(1),
            "test.abs".to_string(),
            text.as_bytes().to_vec(),
        )
        .unwrap();

        let parsed = parse_program(&source)?;
        let lowered = lower_program(parsed);
        let resolved = resolve_program(lowered)?;
        let checked = check_program(resolved)?;

        run_program(&checked, host, limits)
    }

    #[test]
    fn executes_hello_world() {
        let mut host = SpyHost::default();

        run(
            "show \"Hello, World!\"",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap();

        assert_eq!(host.output, "Hello, World!\n");
    }

    #[test]
    fn evaluates_expressions_and_updates_slots() {
        let mut host = SpyHost::default();

        run(
            "total = 10 + 5 * 2\n\
             show total\n\
             total = total + 10\n\
             show total\n\
             show (10 + 5) * 2",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap();

        assert_eq!(host.output, "20\n30\n30\n");
    }

    #[test]
    fn executes_text_and_boolean_operations() {
        let mut host = SpyHost::default();

        run(
            "nome = \"Gabriel\" + \" Almeida\"\n\
             show nome\n\
             show 20 >= 18\n\
             show \"Absoluta\" == \"Absoluta\"",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap();

        assert_eq!(host.output, "Gabriel Almeida\ntrue\ntrue\n");
    }

    #[test]
    fn executes_empty_program() {
        let mut host = SpyHost::default();

        run("", &mut host, RuntimeLimits::default()).unwrap();

        assert!(host.output.is_empty());
    }

    #[test]
    fn stops_after_division_by_zero() {
        let mut host = SpyHost::default();

        let error = run(
            "show \"antes\"\n\
             show 10 / 0\n\
             show \"depois\"",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap_err();

        assert_eq!(error.code, DiagnosticCode::DivisionByZero);

        assert_eq!(host.output, "antes\n");
    }

    #[test]
    fn rejects_runtime_overflow() {
        let mut host = SpyHost::default();

        let error = run(
            "show 9223372036854775807 + 1",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap_err();

        assert_eq!(error.code, DiagnosticCode::ArithmeticOverflow);

        assert!(host.output.is_empty());
    }

    #[test]
    fn enforces_execution_step_limit() {
        let mut host = SpyHost::default();

        let limits = RuntimeLimits {
            max_steps: 2,
            ..RuntimeLimits::default()
        };

        let error = run("show 1", &mut host, limits).unwrap_err();

        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);

        assert!(host.output.is_empty());

        let limits = RuntimeLimits {
            max_steps: 3,
            ..RuntimeLimits::default()
        };

        run("show 1", &mut host, limits).unwrap();

        assert_eq!(host.output, "1\n");
    }

    #[test]
    fn enforces_individual_text_limit() {
        let limits = RuntimeLimits {
            max_text_bytes: 3,
            ..RuntimeLimits::default()
        };

        for text in ["show \"éé\"", "show \"é\" + \"é\""] {
            let mut host = SpyHost::default();

            let error = run(text, &mut host, limits).unwrap_err();

            assert_eq!(error.code, DiagnosticCode::RuntimeLimit);

            assert!(host.output.is_empty());
        }
    }

    #[test]
    fn enforces_cumulative_text_budget() {
        let limits = RuntimeLimits {
            max_total_text_bytes: 3,
            ..RuntimeLimits::default()
        };

        for text in ["nome = \"ab\"\nshow nome", "show \"a\" + \"b\""] {
            let mut host = SpyHost::default();

            let error = run(text, &mut host, limits).unwrap_err();

            assert_eq!(error.code, DiagnosticCode::RuntimeLimit);

            assert!(host.output.is_empty());
        }

        let mut host = SpyHost::default();

        let limits = RuntimeLimits {
            max_total_text_bytes: 4,
            ..RuntimeLimits::default()
        };

        run("show \"a\" + \"b\"", &mut host, limits).unwrap();

        assert_eq!(host.output, "ab\n");
    }

    #[test]
    fn enforces_cumulative_output_limit() {
        let mut host = SpyHost::default();

        let limits = RuntimeLimits {
            max_output_bytes: 3,
            ..RuntimeLimits::default()
        };

        let error = run("show 1\nshow 2", &mut host, limits).unwrap_err();

        assert_eq!(error.code, DiagnosticCode::RuntimeLimit);

        assert_eq!(host.output, "1\n");
    }

    #[test]
    fn stops_when_output_host_fails() {
        struct FailingHost {
            attempts: usize,
        }

        impl RuntimeHost for FailingHost {
            fn emit_output(&mut self, _text: &str) -> Result<(), String> {
                self.attempts += 1;

                Err("output unavailable".to_string())
            }
        }

        let mut host = FailingHost { attempts: 0 };

        let error = run("show 1\nshow 2", &mut host, RuntimeLimits::default()).unwrap_err();

        assert_eq!(error.code, DiagnosticCode::InternalError);

        assert_eq!(host.attempts, 1);
    }

    #[test]
    fn rejects_semantic_errors_before_execution() {
        let mut host = SpyHost::default();

        let error = run(
            "show \"inicio\"\n\
             total = 10\n\
             total = \"invalido\"",
            &mut host,
            RuntimeLimits::default(),
        )
        .unwrap_err();

        assert_eq!(error.code, DiagnosticCode::TypeMismatch);

        assert!(host.output.is_empty());
    }
}
