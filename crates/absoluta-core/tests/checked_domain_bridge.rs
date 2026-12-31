//! Checked domain metadata and transitional pure execution over existing types.

use std::time::{Duration, Instant};

use absoluta_core::backend_compound::{DataError, DataKind, DataValue};
use absoluta_core::backend_contract::{ScalarKind, ScalarValue};
use absoluta_core::backend_control::{CancellationToken, ControlExit, InvocationControl};
use absoluta_core::backend_domain::{
    AtomKind, AtomValue, DomainContract, DomainError, DomainInvokeError, DomainKind, DomainReturn,
    DomainReturnKind, DomainValue,
};
use absoluta_core::backend_project::{ModuleProject, ModuleSource, ProjectError};
use absoluta_core::{
    CheckedProgram, FileId, RuntimeLimits, SourceFile, check_program, lower_program, parse_program,
    resolve_program,
};

fn checked() -> CheckedProgram {
    let source = SourceFile::from_bytes(
        FileId::new(1),
        "domain.abs".into(),
        b"fn identidade(list int numeros) -> list int:\n    numeros".to_vec(),
    )
    .unwrap();
    check_program(resolve_program(lower_program(parse_program(&source).unwrap())).unwrap()).unwrap()
}

fn project() -> ModuleProject {
    ModuleProject::load_with("app", &["repassar", "dividir"], |name, _| {
        let text = match name {
            "app.abs" => {
                "use estoque\npub fn repassar(list int numeros) -> list int:\n    estoque.identidade(numeros)\npub fn dividir(int n) -> int:\n    10 / n\npub fn nao_autorizada() -> int:\n    5"
            }
            "estoque.abs" => "pub fn identidade(list int numeros) -> list int:\n    numeros",
            _ => return None,
        };
        Some(text.as_bytes().to_vec())
    })
    .unwrap()
}

fn control() -> InvocationControl {
    InvocationControl::new(
        CancellationToken::new(),
        Instant::now() + Duration::from_secs(60),
    )
}

fn list(items: Vec<ScalarValue>) -> DomainValue<'static> {
    DomainValue::Atom(AtomValue::Data(DataValue::List {
        element: ScalarKind::Int,
        items,
    }))
}

#[test]
fn checked_contract_derives_exact_signature_and_rejects_foreign_functions() {
    let program = checked();
    let other = checked();
    let contract = DomainContract::from_checked(&program, &program.functions()[0]).unwrap();
    let kind = DomainKind::Atom(AtomKind::Data(DataKind::List(ScalarKind::Int)));
    assert_eq!(contract.parameters(), &[kind]);
    assert_eq!(contract.return_kind(), DomainReturnKind::Value(kind));
    assert!(matches!(
        DomainContract::from_checked(&program, &other.functions()[0]),
        Err(DataError::ForeignFunction)
    ));
}

#[test]
fn domain_contract_is_only_exposed_for_authorized_direct_exports() {
    let project = project();
    let kind = DomainKind::Atom(AtomKind::Data(DataKind::List(ScalarKind::Int)));
    let contract = project
        .export_domain_contract("app", "app", "repassar")
        .unwrap();
    assert_eq!(contract.parameters(), &[kind]);
    assert_eq!(contract.return_kind(), DomainReturnKind::Value(kind));
    for name in ["nao_autorizada", "missing"] {
        assert!(matches!(
            project.export_domain_contract("app", "app", name),
            Err(ProjectError::NotExported)
        ));
    }
    assert!(matches!(
        project.export_domain_contract("app", "estoque", "identidade"),
        Err(ProjectError::NotExported)
    ));
    assert!(matches!(
        project.export_domain_contract("estoque", "app", "repassar"),
        Err(ProjectError::NotImported)
    ));
}

#[test]
fn domain_dispatch_uses_linked_code_and_preserves_typed_empty_lists() {
    let project = project();
    for items in [vec![], vec![7, 12]] {
        let expected: Vec<_> = items.iter().copied().map(ScalarValue::Int).collect();
        let report = project
            .invoke_domain_export(
                "app",
                "app",
                "repassar",
                vec![list(items.into_iter().map(ScalarValue::Int).collect())],
                RuntimeLimits::default(),
                &control(),
            )
            .unwrap();
        let DomainReturn::Value(DomainValue::Atom(AtomValue::Data(DataValue::List {
            element,
            items: actual,
        }))) = report.outcome.unwrap()
        else {
            panic!("wrong return kind");
        };
        assert_eq!(element, ScalarKind::Int);
        assert_eq!(actual, expected);
        assert!(report.usage.is_some());
    }
}

#[test]
fn type_arity_and_budget_rejections_do_not_enter_evaluator() {
    let project = project();
    let limits = RuntimeLimits {
        max_total_list_items: 1,
        ..RuntimeLimits::default()
    };
    let cases = [
        (
            vec![],
            DomainError::Arity {
                expected: 1,
                actual: 0,
            },
        ),
        (
            vec![DomainValue::Atom(AtomValue::Data(DataValue::Scalar(
                ScalarValue::Int(3),
            )))],
            DomainError::Type { index: 0 },
        ),
        (
            vec![list(vec![ScalarValue::Int(1), ScalarValue::Int(2)])],
            DomainError::Data(DataError::TotalListLimit { index: 0, limit: 1 }),
        ),
    ];
    for (arguments, expected) in cases {
        let report = project
            .invoke_domain_export("app", "app", "repassar", arguments, limits, &control())
            .unwrap();
        assert!(matches!(
            report.outcome,
            Err(DomainInvokeError::Domain(error)) if error == expected
        ));
        assert!(report.usage.is_none());
    }
}

#[test]
fn cancelled_requests_and_runtime_failures_remain_distinct() {
    let project = project();
    let token = CancellationToken::new();
    token.cancel();
    let cancelled = InvocationControl::new(token, Instant::now() + Duration::from_secs(60));
    let report = project
        .invoke_domain_export(
            "app",
            "app",
            "repassar",
            vec![list(vec![])],
            RuntimeLimits::default(),
            &cancelled,
        )
        .unwrap();
    assert!(matches!(
        report.outcome,
        Err(DomainInvokeError::Domain(DomainError::Data(
            DataError::Control(ControlExit::Cancelled)
        )))
    ));
    assert!(report.usage.is_none());

    let report = project
        .invoke_domain_export(
            "app",
            "app",
            "dividir",
            vec![DomainValue::Atom(AtomValue::Data(DataValue::Scalar(
                ScalarValue::Int(0),
            )))],
            RuntimeLimits::default(),
            &control(),
        )
        .unwrap();
    assert!(matches!(
        report.outcome,
        Err(DomainInvokeError::Compound(_))
    ));
    assert!(report.usage.is_some());
}

#[test]
fn domain_dispatch_rejects_unallowlisted_public_function_without_execution() {
    let project = project();
    assert!(matches!(
        project.invoke_domain_export(
            "app",
            "app",
            "nao_autorizada",
            vec![],
            RuntimeLimits::default(),
            &control(),
        ),
        Err(ProjectError::NotExported)
    ));
}

#[test]
fn domain_metadata_uses_explicitly_allowed_direct_dependency() {
    let app =
        SourceFile::from_bytes(FileId::new(1), "app.abs".into(), b"use estoque".to_vec()).unwrap();
    let stock = SourceFile::from_bytes(
        FileId::new(2),
        "estoque.abs".into(),
        b"pub fn contar(int n) -> int:\n    n".to_vec(),
    )
    .unwrap();
    let project = ModuleProject::load(&[
        ModuleSource {
            name: "app",
            source: &app,
            exports: &[],
        },
        ModuleSource {
            name: "estoque",
            source: &stock,
            exports: &["contar"],
        },
    ])
    .unwrap();
    let contract = project
        .export_domain_contract("app", "estoque", "contar")
        .unwrap();
    let kind = DomainKind::Atom(AtomKind::Data(DataKind::Scalar(ScalarKind::Int)));
    assert_eq!(contract.parameters(), &[kind]);
    assert_eq!(contract.return_kind(), DomainReturnKind::Value(kind));
}
