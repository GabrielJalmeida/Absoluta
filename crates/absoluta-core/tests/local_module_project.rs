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
    SourceFile::from_bytes(
        FileId::new(id),
        format!("module{id}.abs"),
        text.as_bytes().to_vec(),
    )
    .unwrap()
}

fn module<'a>(name: &'a str, source: &'a SourceFile, exports: &'a [&'a str]) -> ModuleSource<'a> {
    ModuleSource {
        name,
        source,
        exports,
    }
}

fn control() -> InvocationControl {
    InvocationControl::new(
        CancellationToken::new(),
        Instant::now() + Duration::from_secs(60),
    )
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
    let stock = source(
        2,
        "pub fn calcular(int quantidade) -> int:\n    quantidade + 2\nfn privada() -> int:\n    7",
    );
    let project = ModuleProject::load(&[
        module("app", &app, &[]),
        module("estoque", &stock, &["calcular"]),
    ])
    .unwrap();
    assert_eq!(
        project.imports("app").unwrap().collect::<Vec<_>>(),
        vec!["estoque"]
    );
    let control = control();
    for quantity in [3, 10] {
        let result = project
            .invoke_export(
                "app",
                "estoque",
                "calcular",
                vec![DataValue::Scalar(ScalarValue::Int(quantity))],
                RuntimeLimits::default(),
                &control,
            )
            .unwrap();
        assert_eq!(
            result.outcome.unwrap(),
            DataReturn::Value(DataValue::Scalar(ScalarValue::Int(quantity + 2)))
        );
        assert!(result.usage.is_some());
    }
    assert!(matches!(
        project.invoke_export(
            "app",
            "estoque",
            "privada",
            vec![],
            RuntimeLimits::default(),
            &control
        ),
        Err(ProjectError::NotExported)
    ));
    assert!(matches!(
        project.invoke_export(
            "estoque",
            "app",
            "identity",
            vec![],
            RuntimeLimits::default(),
            &control
        ),
        Err(ProjectError::NotImported)
    ));
}

#[test]
fn transitive_import_does_not_forward_access() {
    let app = source(1, "use pedidos");
    let orders = source(2, "use estoque");
    let stock = source(3, "pub fn contar() -> int:\n    1");
    let project = ModuleProject::load(&[
        module("app", &app, &[]),
        module("pedidos", &orders, &[]),
        module("estoque", &stock, &["contar"]),
    ])
    .unwrap();
    assert!(matches!(
        project.invoke_export(
            "app",
            "estoque",
            "contar",
            vec![],
            RuntimeLimits::default(),
            &control()
        ),
        Err(ProjectError::NotImported)
    ));
}

#[test]
fn imports_reject_unknown_duplicate_self_and_indirect_cycles() {
    let a = source(1, "use b");
    let b = source(2, "use a");
    let dup = source(3, "use b\nuse b");
    let empty = source(4, "fn f() -> int:\n    1");
    assert!(matches!(
        ModuleProject::load(&[module("a", &a, &[])]),
        Err(ProjectError::UnknownImport { .. })
    ));
    assert!(matches!(
        ModuleProject::load(&[module("b", &a, &[])]),
        Err(ProjectError::Cycle)
    ));
    assert!(matches!(
        ModuleProject::load(&[module("a", &a, &[]), module("b", &b, &[])]),
        Err(ProjectError::Cycle)
    ));
    assert!(matches!(
        ModuleProject::load(&[module("a", &dup, &[]), module("b", &empty, &[])]),
        Err(ProjectError::DuplicateImport { .. })
    ));
}

#[test]
fn source_and_name_collisions_and_paths_are_rejected() {
    let a = source(1, "fn f() -> int:\n    1");
    let b = source(2, "fn f() -> int:\n    1");
    assert!(matches!(
        ModuleProject::load(&[module("../estoque", &a, &[])]),
        Err(ProjectError::InvalidName { .. })
    ));
    assert!(matches!(
        ModuleProject::load(&[module("a", &a, &[]), module("A", &b, &[])]),
        Err(ProjectError::DuplicateName { .. })
    ));
    assert!(matches!(
        ModuleProject::load(&[module("a", &a, &[]), module("b", &a, &[])]),
        Err(ProjectError::DuplicateSource { .. })
    ));
}

#[test]
fn imports_never_run_top_level_or_admit_effectful_exports() {
    let top = source(1, "show 1");
    let app = source(4, "use b\nshow b.f()");
    let imported_top = source(5, "pub fn f() -> int:\n    1\n\nshow f()");
    let effect = source(2, "pub fn f():\n    show 1");
    let valid = source(3, "pub fn f() -> int:\n    1");
    // Root top level is the program; imported top level is rejected.
    assert!(ModuleProject::load(&[module("a", &top, &[])]).is_ok());
    assert!(matches!(
        ModuleProject::load(&[module("a", &app, &[]), module("b", &imported_top, &[])]),
        Err(ProjectError::ExecutableTopLevel { module: 1 })
    ));
    assert!(matches!(
        ModuleProject::load(&[module("a", &effect, &["f"])]),
        Err(ProjectError::InvalidExport { .. })
    ));
    assert!(matches!(
        ModuleProject::load(&[module("a", &valid, &["missing"])]),
        Err(ProjectError::UnknownExport { .. })
    ));
    assert!(matches!(
        ModuleProject::load(&[module("a", &valid, &["f", "f"])]),
        Err(ProjectError::InvalidExport { .. })
    ));
}

#[test]
fn public_qualified_calls_execute_inside_absoluta_and_keep_private_helpers_local() {
    let app = source(
        1,
        "use estoque\npub fn consultar(int n) -> int:\n    estoque.consultar(n)",
    );
    let stock = source(
        2,
        "model Produto:\n    int quantidade\npub fn consultar(int n) -> int:\n    Produto produto:\n        quantidade: n\n    interna(produto.quantidade)\nfn interna(int n) -> int:\n    n + 2",
    );
    let project = ModuleProject::load(&[
        module("app", &app, &["consultar"]),
        module("estoque", &stock, &[]),
    ])
    .unwrap();
    let report = project
        .invoke_export(
            "app",
            "app",
            "consultar",
            vec![DataValue::Scalar(ScalarValue::Int(10))],
            RuntimeLimits::default(),
            &control(),
        )
        .unwrap();
    assert_eq!(
        report.outcome.unwrap(),
        DataReturn::Value(DataValue::Scalar(ScalarValue::Int(12)))
    );
}

#[test]
fn private_and_nonimported_source_calls_are_rejected_before_execution() {
    let stock = source(
        2,
        "fn privada() -> int:\n    3\npub fn aberta() -> int:\n    privada()",
    );
    for text in [
        "use estoque\npub fn f() -> int:\n    estoque.privada()",
        "pub fn f() -> int:\n    estoque.aberta()",
        "use estoque\npub fn f() -> int:\n    aberta()",
    ] {
        let app = source(1, text);
        assert!(matches!(
            ModuleProject::load(&[module("app", &app, &["f"]), module("estoque", &stock, &[])]),
            Err(ProjectError::Compile { .. })
        ));
    }
    assert!(matches!(
        ModuleProject::load(&[module("estoque", &stock, &["privada"])]),
        Err(ProjectError::UnknownExport { .. })
    ));
}

#[test]
fn transitive_effects_are_denied_across_qualified_calls() {
    let app = source(1, "use estoque\npub fn f():\n    estoque.efeito()");
    let stock = source(2, "pub fn efeito():\n    show 1");
    assert!(matches!(
        ModuleProject::load(&[module("app", &app, &["f"]), module("estoque", &stock, &[])]),
        Err(ProjectError::InvalidExport { .. })
    ));
}

#[test]
fn source_provider_loads_only_reachable_named_abs_files() {
    let mut requested = Vec::new();
    let project = ModuleProject::load_with("app", &["f"], |name, limit| {
        requested.push(name.to_owned());
        let text = match name {
            "app.abs" => "use estoque\npub fn f() -> int:\n    estoque.total()",
            "estoque.abs" => "pub fn total() -> int:\n    42",
            _ => return None,
        };
        (text.len() <= limit).then(|| text.as_bytes().to_vec())
    })
    .unwrap();
    assert_eq!(requested, ["app.abs", "estoque.abs"]);
    let report = project
        .invoke_export(
            "app",
            "app",
            "f",
            vec![],
            RuntimeLimits::default(),
            &control(),
        )
        .unwrap();
    assert_eq!(
        report.outcome.unwrap(),
        DataReturn::Value(DataValue::Scalar(ScalarValue::Int(42)))
    );
}

#[test]
fn source_provider_rejects_invalid_names_missing_files_and_oversized_responses() {
    let mut reads = 0;
    assert!(matches!(
        ModuleProject::load_with("../app", &[], |_, _| {
            reads += 1;
            None
        }),
        Err(ProjectError::InvalidName { .. })
    ));
    assert_eq!(reads, 0);
    assert!(matches!(
        ModuleProject::load_with("app", &[], |_, _| None),
        Err(ProjectError::SourceUnavailable { .. })
    ));
    assert!(matches!(
        ModuleProject::load_with("app", &[], |_, limit| Some(vec![b' '; limit + 1])),
        Err(ProjectError::SourceBudget)
    ));
}
