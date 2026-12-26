//! Static file surface. No filesystem host is exposed to scripts.
use absoluta_core::{
    AssignmentKind, Builtin, CapabilitySet, CheckedExprKind, CheckedProgram, CheckedStmtKind,
    Condition, Diagnostic, DiagnosticCode, Effect, EffectTarget, ExprKind, FileId, InputError,
    RuntimeHost, RuntimeLimits, SourceFile, StmtKind, Type, analyze_effects, check_program,
    lower_program, parse_program, resolve_program, run_program_with_capabilities,
};

const PROGRAM: &str =
    "read conteudo from: \"entrada/dados.txt\"\nsave conteudo to: \"saida/dados.txt\"";

fn source(text: &str) -> SourceFile {
    SourceFile::from_bytes(FileId::new(1), "test.abs".into(), text.as_bytes().to_vec()).unwrap()
}

fn checked(text: &str) -> Result<CheckedProgram, Diagnostic> {
    let program = parse_program(&source(text))?;
    check_program(resolve_program(lower_program(program))?)
}

#[test]
fn parses_named_command_and_preserves_label_span() {
    let file = source(PROGRAM);
    let program = parse_program(&file).unwrap();
    let StmtKind::Call(call) = &program.statements[1].kind else {
        panic!("expected command");
    };
    let ExprKind::NamedCommand {
        callee,
        first,
        options,
    } = &call.kind
    else {
        panic!("expected named command");
    };
    assert_eq!(callee, "save");
    assert!(matches!(&first.kind, ExprKind::Name(name) if name == "conteudo"));
    assert_eq!(options.len(), 1);
    assert_eq!(options[0].name, "to");
    assert_eq!(file.slice(options[0].name_span), Some("to"));
    assert!(matches!(&options[0].value.kind, ExprKind::Text(path) if path == "saida/dados.txt"));
}

#[test]
fn option_names_are_contextual_not_keywords() {
    assert!(checked("to = \"destino\"\nshow to").is_ok());
    let program = parse_program(&source("custom \"x\" destination: \"y\"")).unwrap();
    let StmtKind::Call(call) = &program.statements[0].kind else {
        panic!("expected call");
    };
    assert!(matches!(&call.kind, ExprKind::NamedCommand { .. }));
}

#[test]
fn accepts_full_expressions_in_both_command_arguments() {
    let program = checked("save \"a\" + \"b\" to: \"saida/\" + \"x.txt\"").unwrap();
    let CheckedStmtKind::Call(call) = &program.statements()[0].kind else {
        panic!("expected call");
    };
    let CheckedExprKind::Call { callee, args } = &call.kind else {
        panic!("expected builtin");
    };
    assert_eq!(*callee, Builtin::Save);
    assert_eq!(args.len(), 2);
    assert!(
        args.iter()
            .all(|arg| matches!(&arg.kind, CheckedExprKind::Binary { .. }))
    );
}

#[test]
fn normalizes_named_and_regular_forms_to_same_typed_call() {
    let program = checked("conteudo = read(\"entrada/dados.txt\")\nsave conteudo to: \"saida/dados.txt\"\nsave(conteudo, \"saida/dados.txt\")").unwrap();
    assert_eq!(program.slot_types(), &[Type::Text]);
    let [_, named, regular] = program.statements() else {
        panic!("expected three statements");
    };
    for stmt in [named, regular] {
        let CheckedStmtKind::Call(call) = &stmt.kind else {
            panic!("expected call");
        };
        assert_eq!(call.ty, Type::Unit);
        let CheckedExprKind::Call { callee, args } = &call.kind else {
            panic!("expected builtin");
        };
        assert_eq!(*callee, Builtin::Save);
        assert_eq!(
            args.iter().map(|arg| arg.ty).collect::<Vec<_>>(),
            [Type::Text, Type::Text]
        );
        assert!(matches!(&args[0].kind, CheckedExprKind::Variable(slot) if slot.index() == 0));
        assert!(matches!(&args[1].kind, CheckedExprKind::Text(path) if path == "saida/dados.txt"));
    }
}

#[test]
fn rejects_malformed_command_options() {
    for text in [
        "save \"x\" to:",
        "save \"x\" to \"y\"",
        "save \"x\"to: \"y\"",
        "save \"x\" to:\n    \"y\"",
        "save \"x\" to: \"y\" trailing",
    ] {
        let error = parse_program(&source(text)).unwrap_err();
        assert_eq!(
            error.code,
            DiagnosticCode::UnexpectedSyntax,
            "{text}: {error:?}"
        );
    }
}

#[test]
fn bounds_number_of_command_options() {
    let mut text = String::from("save \"x\"");
    for _ in 0..17 {
        text.push_str(" to: \"y\"");
    }
    let error = parse_program(&source(&text)).unwrap_err();
    assert_eq!(error.code, DiagnosticCode::UnexpectedSyntax);
    assert!(error.message.contains("option limit"));
}

#[test]
fn checks_supported_labels_without_special_parser_rules() {
    for text in [
        "save \"x\" path: \"y\"",
        "save \"x\" to: \"y\" to: \"z\"",
        "show \"x\" to: \"y\"",
        "read \"x\" schema: \"y\"",
        "fn f(a):\n    show a\nf \"x\" to: \"y\"",
    ] {
        assert!(parse_program(&source(text)).is_ok(), "{text}");
        assert_eq!(
            checked(text).unwrap_err().code,
            DiagnosticCode::InvalidSignature,
            "{text}"
        );
    }
    assert_eq!(
        checked("custom \"x\" to: \"y\"").unwrap_err().code,
        DiagnosticCode::UndefinedName
    );
}

#[test]
fn validates_file_signatures_and_rejects_unit_binding() {
    for text in [
        "read 42",
        "read()",
        "save \"x\"",
        "save 1 to: \"y\"",
        "save \"x\" to: false",
        "save(\"x\", \"y\", \"z\")",
    ] {
        assert_eq!(
            checked(text).unwrap_err().code,
            DiagnosticCode::InvalidSignature,
            "{text}"
        );
    }
    assert_eq!(
        checked("x = save(\"x\", \"y\")").unwrap_err().code,
        DiagnosticCode::TypeMismatch
    );
}

#[test]
fn protects_catalog_names_and_exposes_static_signatures() {
    assert_eq!(Builtin::lookup("read"), Some(Builtin::Read));
    assert_eq!(Builtin::lookup("save"), Some(Builtin::Save));
    assert_eq!(Builtin::Save.spec().command_options, &["to"]);
    for text in ["read = 1", "save = 2", "fn save(a):\n    return a"] {
        assert_eq!(
            checked(text).unwrap_err().code,
            DiagnosticCode::NameConflict,
            "{text}"
        );
    }
}

#[test]
fn reports_independent_file_effects_and_unresolved_targets() {
    let requirements = analyze_effects(&checked(PROGRAM).unwrap()).unwrap();
    assert_eq!(requirements.len(), 2);
    assert_eq!(requirements[0].effect, Effect::FileRead);
    assert_eq!(requirements[1].effect, Effect::FileWriteNew);
    for requirement in requirements {
        assert_eq!(requirement.target, EffectTarget::FilePathUnresolved);
        assert_eq!(requirement.target.target_kind(), "dynamic");
        assert_eq!(requirement.condition, Condition::Always);
    }
}

#[test]
fn follows_file_effects_transitively_and_conservatively() {
    let program = checked("fn copy(text_path):\n    value = read text_path\n    save value to: \"saida/x.txt\"\nif false:\n    copy(\"entrada/x.txt\")").unwrap();
    let requirements = analyze_effects(&program).unwrap();
    assert_eq!(requirements.len(), 2);
    assert!(
        requirements
            .iter()
            .all(|req| req.condition == Condition::May)
    );
    let unreachable = checked("fn unused(text_path):\n    return read text_path\nshow 1").unwrap();
    let requirements = analyze_effects(&unreachable).unwrap();
    assert_eq!(requirements.len(), 1);
    assert_eq!(requirements[0].effect, Effect::ConsoleWrite);
}

#[derive(Default)]
struct Spy {
    calls: usize,
}

impl RuntimeHost for Spy {
    fn emit_output(&mut self, _: &str) -> Result<(), String> {
        self.calls += 1;
        Ok(())
    }

    fn read_input(&mut self, _: usize) -> Result<Option<Vec<u8>>, InputError> {
        self.calls += 1;
        Ok(Some(b"unexpected input".to_vec()))
    }
}

#[test]
fn denies_file_execution_before_any_console_or_file_effect() {
    let capabilities = CapabilitySet::console()
        .with(Effect::FileRead)
        .with(Effect::FileWriteNew);
    assert!(!capabilities.allows(Effect::FileRead));
    assert!(!capabilities.allows(Effect::FileWriteNew));
    for text in [
        "show 1\nask nome\nx = read \"entrada/x.txt\"",
        "show 1\nsave \"secret\" to: \"saida/x.txt\"",
        "if false:\n    save \"x\" to: \"saida/x.txt\"",
    ] {
        let mut spy = Spy::default();
        let program = checked(text).unwrap();
        let error = run_program_with_capabilities(
            &program,
            &mut spy,
            RuntimeLimits::default(),
            capabilities,
        )
        .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::CapabilityDenied);
        assert_eq!(spy.calls, 0);
    }
}

#[test]
fn parses_read_binding_and_preserves_source_spans() {
    let file = source("read dados from: caminho");
    let program = parse_program(&file).unwrap();
    let StmtKind::Read {
        name,
        name_span,
        from_span,
        path,
    } = &program.statements[0].kind
    else {
        panic!("expected read binding");
    };
    assert_eq!(name, "dados");
    assert_eq!(file.slice(*name_span), Some("dados"));
    assert_eq!(file.slice(*from_span), Some("from"));
    assert_eq!(file.slice(path.span), Some("caminho"));
    assert!(matches!(&path.kind, ExprKind::Name(name) if name == "caminho"));
}

#[test]
fn read_binding_normalizes_to_a_typed_call_and_reuses_slot() {
    let program = checked(
        "read dados from: \"entrada/a.txt\"\nread dados from: \"entrada/b.txt\"\nshow dados",
    )
    .unwrap();
    assert_eq!(program.slot_types(), &[Type::Text]);
    for (index, action) in [AssignmentKind::Create, AssignmentKind::Update]
        .into_iter()
        .enumerate()
    {
        let CheckedStmtKind::Assignment {
            slot,
            action: actual,
            value,
            ..
        } = &program.statements()[index].kind
        else {
            panic!("expected assignment");
        };
        assert_eq!(*actual, action);
        assert_eq!(slot.index(), 0);
        assert_eq!(value.ty, Type::Text);
        assert!(
            matches!(&value.kind, CheckedExprKind::Call { callee: Builtin::Read, args } if args.len() == 1)
        );
    }
}

#[test]
fn read_requires_a_name_and_a_single_from_option() {
    for text in [
        "read \"dados\" from: \"a.txt\"",
        "read (dados) from: \"a.txt\"",
        "read dados from:",
        "read dados from: \"a.txt\" from: \"b.txt\"",
        "read dados from: \"a.txt\" to: \"b.txt\"",
    ] {
        assert_eq!(
            parse_program(&source(text)).unwrap_err().code,
            DiagnosticCode::UnexpectedSyntax,
            "{text}"
        );
    }
}

#[test]
fn read_binding_respects_scope_types_and_existing_names() {
    assert_eq!(
        checked("read dados from: dados").unwrap_err().code,
        DiagnosticCode::UndefinedName
    );
    assert_eq!(
        checked("read show from: \"a.txt\"").unwrap_err().code,
        DiagnosticCode::NameConflict
    );
    assert_eq!(
        checked("dados = 1\nread dados from: \"a.txt\"")
            .unwrap_err()
            .code,
        DiagnosticCode::TypeMismatch
    );
    assert_eq!(
        checked("read dados from: 7").unwrap_err().code,
        DiagnosticCode::InvalidSignature
    );
    assert_eq!(
        checked("if true:\n    read dados from: \"a.txt\"\nshow dados")
            .unwrap_err()
            .code,
        DiagnosticCode::UndefinedName
    );
    assert!(checked("from = \"a.txt\"\nread dados from: from\nshow dados").is_ok());
}

#[test]
fn read_binding_has_no_implicit_console_output_and_keeps_regular_call() {
    for text in [
        "read dados from: \"entrada/a.txt\"",
        "dados = read(\"entrada/a.txt\")",
        "dados = read \"entrada/a.txt\"",
    ] {
        let requirements = analyze_effects(&checked(text).unwrap()).unwrap();
        assert_eq!(requirements.len(), 1);
        assert_eq!(requirements[0].effect, Effect::FileRead);
    }
    let requirements = analyze_effects(
        &checked(
            "fn copy():\n    read dados from: \"entrada/a.txt\"\n    return dados\nshow copy()",
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        requirements.iter().map(|r| r.effect).collect::<Vec<_>>(),
        [Effect::ConsoleWrite, Effect::FileRead]
    );
}
