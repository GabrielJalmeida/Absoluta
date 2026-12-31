//! Explicit caller-supplied module sources, no IO or implicit execution.

use std::time::{Duration, Instant};

use absoluta_core::backend_compound::{DataReturn, DataValue};
use absoluta_core::backend_contract::ScalarValue;
use absoluta_core::backend_control::{CancellationToken, InvocationControl};
use absoluta_core::backend_project::{ModuleProject, ModuleSource, ProjectError};
use absoluta_core::{
    DiagnosticCode, FileId, RuntimeLimits, SourceFile, StmtKind, lower_program, parse_program,
    resolve_program,
};

fn source(id: u32, text: &str) -> SourceFile {
    SourceFile::from_bytes(FileId::new(id), format!("module{id}.abs"), text.as_bytes().to_vec()).unwrap()
}

fn module<'a>(name: &'a str, source: &'a SourceFile, exports: &'a [&'a str]) -> ModuleSource<'a> {
    ModuleSource { name, source, exports }
}

fn control() -> InvocationControl {
    InvocationControl::new(CancellationToken::new(), Instant::now() + Duration::from_secs(60))
}

#[test]
fn use_is_contextual_top_level_and_requires_project_resolution() {
    let source = source(1, "use estoque\n");
    let ast = parse_program(&source).unwrap();
    assert!(matches!(&ast.statements[0].kind, StmtKind::Use(name) if name == "estoque"));
    assert_eq!(
        resolve_program(lower_program(ast)).unwrap_err().code,
        DiagnosticCode::UnsupportedFeature
    );
    assert!(parse_program(&self::source(2, "if true:\n    use estoque")).is_err());
    assert!(parse_program(&self::source(3, "use estoque.produtos")).is_err());
    assert!(parse_program(&self::source(4, "use = 1\nshow use")).is_ok());
}

#[test]
fn explicit_exports_dispatch_checked_code_in_fresh_frames() {
    let app = source(1, "use estoque\nfn identity(int a) -> int:\n    a");
    let stock = source(2, "fn calcular(int quantidade) -> int:\n    quantidade + 2\nfn privada() -> int:\n    7");
    let project = ModuleProject::load(&[
        module("app", &app, &[]),
        module("estoque", &stock, &["calcular"]),
    ]).unwrap();
    assert_eq!(project.imports("app").unwrap().collect::<Vec<_>>(), vec!["estoque"]);
    let control = control();
    for quantity in [3, 10] {
        let result = project.invoke_export(
            "app", "estoque", "calcular", vec![DataValue::Scalar(ScalarValue::Int(quantity))],
            RuntimeLimits::default(), &control,
        ).unwrap();
        assert_eq!(result.outcome.unwrap(), DataReturn::Value(DataValue::Scalar(ScalarValue::Int(quantity + 2))));
        assert!(result.usage.is_some());
    }
    assert!(matches!(
        project.invoke_export("app", "estoque", "privada", vec![], RuntimeLimits::default(), &control),
        Err(ProjectError::NotExported)
    ));
    assert!(matches!(
        project.invoke_export("estoque", "app", "identity", vec![], RuntimeLimits::default(), &control),
        Err(ProjectError::NotImported)
    ));
}

#[test]
fn transitive_import_does_not_forward_access() {
    let app = source(1, "use pedidos");
    let orders = source(2, "use estoque");
    let stock = source(3, "fn contar() -> int:\n    1");
    let project = ModuleProject::load(&[
        module("app", &app, &[]),
        module("pedidos", &orders, &[]),
        module("estoque", &stock, &["contar"]),
    ]).unwrap();
    assert!(matches!(
        project.invoke_export("app", "estoque", "contar", vec![], RuntimeLimits::default(), &control()),
        Err(ProjectError::NotImported)
    ));
}

#[test]
fn imports_reject_unknown_duplicate_self_and_indirect_cycles() {
    let a = source(1, "use b");
    let b = source(2, "use a");
    let dup = source(3, "use b\nuse b");
    let empty = source(4, "fn f() -> int:\n    1");
    assert!(matches!(ModuleProject::load(&[module("a", &a, &[])]), Err(ProjectError::UnknownImport { .. })));
    assert!(matches!(ModuleProject::load(&[module("b", &a, &[])]), Err(ProjectError::Cycle)));
    assert!(matches!(ModuleProject::load(&[module("a", &a, &[]), module("b", &b, &[])]), Err(ProjectError::Cycle)));
    assert!(matches!(ModuleProject::load(&[module("a", &dup, &[]), module("b", &empty, &[])]), Err(ProjectError::DuplicateImport { .. })));
}

#[test]
fn source_and_name_collisions_and_paths_are_rejected() {
    let a = source(1, "fn f() -> int:\n    1");
    let b = source(2, "fn f() -> int:\n    1");
    assert!(matches!(ModuleProject::load(&[module("../estoque", &a, &[])]), Err(ProjectError::InvalidName { .. })));
    assert!(matches!(ModuleProject::load(&[module("a", &a, &[]), module("A", &b, &[])]), Err(ProjectError::DuplicateName { .. })));
    assert!(matches!(ModuleProject::load(&[module("a", &a, &[]), module("b", &a, &[])]), Err(ProjectError::DuplicateSource { .. })));
}

#[test]
fn imports_never_run_top_level_or_admit_effectful_exports() {
    let top = source(1, "show 1");
    let effect = source(2, "fn f():\n    show 1");
    let valid = source(3, "fn f() -> int:\n    1");
    assert!(matches!(ModuleProject::load(&[module("a", &top, &[])]), Err(ProjectError::ExecutableTopLevel { .. })));
    assert!(matches!(ModuleProject::load(&[module("a", &effect, &["f"])]), Err(ProjectError::InvalidExport { .. })));
    assert!(matches!(ModuleProject::load(&[module("a", &valid, &["missing"])]), Err(ProjectError::UnknownExport { .. })));
    assert!(matches!(ModuleProject::load(&[module("a", &valid, &["f", "f"])]), Err(ProjectError::InvalidExport { .. })));
}
