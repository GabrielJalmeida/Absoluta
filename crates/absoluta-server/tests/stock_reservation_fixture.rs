//! F6e.2a.1: exercise checked pure .abs reservation rules, never the HTTP
//! manifest or persistence. Every supplied state here comes from the test host.
use absoluta_core::backend_codec::CodecLimits;
use absoluta_core::backend_compound::DataKind;
use absoluta_core::backend_contract::ScalarKind;
use absoluta_core::backend_control::CancellationToken;
use absoluta_core::backend_project::ModuleProject;
use absoluta_server::domain::{
    AtomSpec, DomainGateway, DomainManifestRoute, DomainOperation, FieldSpec, KindSpec, ModelSpec,
    ReturnSpec,
};
use absoluta_server::{DispatchError, Method, Reply, Request};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const INT: FieldSpec<'static> = FieldSpec::Data(DataKind::Scalar(ScalarKind::Int));
const RESERVA: ModelSpec<'static> = ModelSpec {
    name: "reservas.Reserva",
    fields: &[
        ("id", INT),
        ("quantidade", INT),
        ("ativa", FieldSpec::Data(DataKind::Scalar(ScalarKind::Bool))),
    ],
};
const SALDO: ModelSpec<'static> = ModelSpec {
    name: "reservas.Saldo",
    fields: &[("quantidade", INT)],
};
const ESTADO: ModelSpec<'static> = ModelSpec {
    name: "reservas.EstadoEstoque",
    fields: &[
        ("produto_id", INT),
        ("quantidade_total", INT),
        ("reservas", FieldSpec::ModelList(RESERVA)),
    ],
};
const STATE: KindSpec<'static> = KindSpec::Atom(AtomSpec::Model(ESTADO));
const NUMBER: KindSpec<'static> = KindSpec::Atom(AtomSpec::Data(DataKind::Scalar(ScalarKind::Int)));
const STATE_RESULT: ReturnSpec<'static> = ReturnSpec::Value(KindSpec::Result {
    success: AtomSpec::Model(ESTADO),
    failure: AtomSpec::Data(DataKind::Scalar(ScalarKind::Text)),
});
const SALDO_RESULT: ReturnSpec<'static> = ReturnSpec::Value(KindSpec::Result {
    success: AtomSpec::Model(SALDO),
    failure: AtomSpec::Data(DataKind::Scalar(ScalarKind::Text)),
});
const ROUTES: [DomainManifestRoute<'static>; 3] = [
    DomainManifestRoute {
        path: "/reservar",
        caller: "reservas",
        target: "reservas",
        root: "reservar",
        parameters: &[STATE, NUMBER, NUMBER],
        result: STATE_RESULT,
        operation: DomainOperation::Stateless,
    },
    DomainManifestRoute {
        path: "/cancelar",
        caller: "reservas",
        target: "reservas",
        root: "cancelar",
        parameters: &[STATE, NUMBER],
        result: STATE_RESULT,
        operation: DomainOperation::Stateless,
    },
    DomainManifestRoute {
        path: "/disponivel",
        caller: "reservas",
        target: "reservas",
        root: "disponivel",
        parameters: &[STATE],
        result: SALDO_RESULT,
        operation: DomainOperation::Stateless,
    },
];
const SOURCE: &str = include_str!("../fixtures/stock_reservation_poc.abs");

fn project() -> ModuleProject {
    let exports = ["reservar", "cancelar", "disponivel"];
    ModuleProject::load_with("reservas", &exports, |name, max| {
        (name == "reservas.abs" && SOURCE.len() <= max).then(|| SOURCE.as_bytes().to_vec())
    })
    .unwrap()
}

fn gateway(project: &ModuleProject) -> DomainGateway<'_> {
    DomainGateway::boot_manifest(project, &ROUTES, CodecLimits::default()).unwrap()
}

fn raw(gate: &mut DomainGateway<'_>, path: &str, body: &[u8]) -> Result<Reply, DispatchError> {
    gate.dispatch(
        Request {
            method: Method::Post,
            path,
            content_type: Some("application/json"),
            body,
        },
        &CancellationToken::new(),
        Instant::now() + Duration::from_secs(5),
    )
}

fn invoke(gate: &mut DomainGateway<'_>, path: &str, body: Value) -> Value {
    let bytes = serde_json::to_vec(&body).unwrap();
    let Reply::Value(response) = raw(gate, path, &bytes).unwrap() else {
        panic!("expected checked response");
    };
    serde_json::from_slice(&response).unwrap()
}

fn state(total: i64, reservas: Value) -> Value {
    json!({"produto_id":1,"quantidade_total":total,"reservas":reservas})
}

fn reservation(id: i64, quantity: i64, active: bool) -> Value {
    json!({"id":id,"quantidade":quantity,"ativa":active})
}

#[test]
fn checked_reserve_cancel_conserves_total_and_refuses_oversell() {
    let project = project();
    let mut gate = gateway(&project);
    let initial = state(10, json!([]));
    let first = state(10, json!([reservation(11, 6, true)]));
    assert_eq!(
        invoke(&mut gate, "/reservar", json!([initial, 11, 6])),
        json!({"ok":first})
    );
    assert_eq!(
        invoke(&mut gate, "/disponivel", json!([first])),
        json!({"ok":{"quantidade":4}})
    );
    assert_eq!(
        invoke(&mut gate, "/reservar", json!([first, 12, 5])),
        json!({"fail":"Sem estoque"})
    );
    let full = state(
        10,
        json!([reservation(11, 6, true), reservation(12, 4, true)]),
    );
    assert_eq!(
        invoke(&mut gate, "/reservar", json!([first, 12, 4])),
        json!({"ok":full})
    );
    assert_eq!(
        invoke(&mut gate, "/disponivel", json!([full])),
        json!({"ok":{"quantidade":0}})
    );
    let cancelled = state(
        10,
        json!([reservation(11, 6, false), reservation(12, 4, true)]),
    );
    assert_eq!(
        invoke(&mut gate, "/cancelar", json!([full, 11])),
        json!({"ok":cancelled})
    );
    assert_eq!(
        invoke(&mut gate, "/disponivel", json!([cancelled])),
        json!({"ok":{"quantidade":6}})
    );
    // Calls only return a candidate; earlier host-owned inputs remain unchanged.
    assert_eq!(
        invoke(&mut gate, "/disponivel", json!([initial])),
        json!({"ok":{"quantidade":10}})
    );
    assert_eq!(
        invoke(&mut gate, "/disponivel", json!([full])),
        json!({"ok":{"quantidade":0}})
    );
}

#[test]
fn cancelled_identifier_is_retained_and_cannot_release_stock_twice() {
    let project = project();
    let mut gate = gateway(&project);
    let active = state(7, json!([reservation(1, 7, true)]));
    let inactive = state(7, json!([reservation(1, 7, false)]));
    assert_eq!(
        invoke(&mut gate, "/reservar", json!([active, 1, 1])),
        json!({"fail":"reserva duplicada"})
    );
    assert_eq!(
        invoke(&mut gate, "/cancelar", json!([active, 1])),
        json!({"ok":inactive})
    );
    assert_eq!(
        invoke(&mut gate, "/cancelar", json!([inactive, 1])),
        json!({"fail":"reserva ja cancelada"})
    );
    assert_eq!(
        invoke(&mut gate, "/reservar", json!([inactive, 1, 7])),
        json!({"fail":"reserva duplicada"})
    );
    assert_eq!(
        invoke(&mut gate, "/cancelar", json!([inactive, 2])),
        json!({"fail":"reserva nao encontrada"})
    );
    assert_eq!(
        invoke(&mut gate, "/disponivel", json!([inactive])),
        json!({"ok":{"quantidade":7}})
    );
}

#[test]
fn invalid_commands_and_invalid_prior_states_are_rejected() {
    let project = project();
    let mut gate = gateway(&project);
    let empty = state(10, json!([]));
    for (id, quantity) in [(0, 1), (-1, 1), (1, 0), (1, -1)] {
        assert_eq!(
            invoke(&mut gate, "/reservar", json!([empty, id, quantity])),
            json!({"fail":"reserva invalida"})
        );
    }
    assert_eq!(
        invoke(&mut gate, "/cancelar", json!([empty, 0])),
        json!({"fail":"reserva invalida"})
    );
    for (invalid, reason) in [
        (
            json!({"produto_id":0,"quantidade_total":10,"reservas":[]}),
            "produto invalido",
        ),
        (state(-1, json!([])), "estoque invalido"),
        (
            state(10, json!([reservation(0, 1, true)])),
            "reserva invalida",
        ),
        (
            state(10, json!([reservation(1, 0, false)])),
            "reserva invalida",
        ),
        (
            state(
                10,
                json!([reservation(1, 1, true), reservation(1, 2, false)]),
            ),
            "reserva duplicada",
        ),
        (
            state(
                10,
                json!([reservation(1, 6, true), reservation(2, 5, true)]),
            ),
            "estado inconsistente",
        ),
    ] {
        let expected = json!({"fail":reason});
        assert_eq!(invoke(&mut gate, "/disponivel", json!([invalid])), expected);
        assert_eq!(
            invoke(&mut gate, "/reservar", json!([invalid, 9, 1])),
            expected
        );
        assert_eq!(
            invoke(&mut gate, "/cancelar", json!([invalid, 1])),
            expected
        );
    }
}

#[test]
fn signed_integer_extremes_use_subtraction_not_overflowing_sums() {
    let project = project();
    let mut gate = gateway(&project);
    let initial = state(i64::MAX, json!([]));
    let full = state(i64::MAX, json!([reservation(1, i64::MAX, true)]));
    assert_eq!(
        invoke(&mut gate, "/reservar", json!([initial, 1, i64::MAX])),
        json!({"ok":full})
    );
    assert_eq!(
        invoke(&mut gate, "/reservar", json!([full, 2, 1])),
        json!({"fail":"Sem estoque"})
    );
    let invalid = state(
        i64::MAX,
        json!([reservation(1, i64::MAX, true), reservation(2, 1, true)]),
    );
    assert_eq!(
        invoke(&mut gate, "/disponivel", json!([invalid])),
        json!({"fail":"estado inconsistente"})
    );
    let cancelled = state(i64::MAX, json!([reservation(1, i64::MAX, false)]));
    assert_eq!(
        invoke(&mut gate, "/cancelar", json!([full, 1])),
        json!({"ok":cancelled})
    );
    assert_eq!(
        invoke(&mut gate, "/disponivel", json!([cancelled])),
        json!({"ok":{"quantidade":i64::MAX}})
    );
}

#[test]
fn bounded_history_preserves_cancelled_identifiers_without_eviction() {
    let project = project();
    let mut gate = gateway(&project);
    let entries: Vec<_> = (1..=32).map(|id| reservation(id, 1, false)).collect();
    let full = state(10, json!(entries));
    assert_eq!(
        invoke(&mut gate, "/disponivel", json!([full])),
        json!({"ok":{"quantidade":10}})
    );
    assert_eq!(
        invoke(&mut gate, "/reservar", json!([full, 33, 1])),
        json!({"fail":"limite da fixture"})
    );
    assert_eq!(
        invoke(&mut gate, "/reservar", json!([full, 1, 1])),
        json!({"fail":"reserva duplicada"})
    );
    let oversized = state(
        10,
        json!(
            (1..=33)
                .map(|id| reservation(id, 1, false))
                .collect::<Vec<_>>()
        ),
    );
    assert_eq!(
        invoke(&mut gate, "/disponivel", json!([oversized])),
        json!({"fail":"limite da fixture"})
    );
}

#[test]
fn strict_codec_rejects_non_nominal_fields_and_wrong_scalar_kinds() {
    let project = project();
    let mut gate = gateway(&project);
    for body in [
        br#"[{"produto_id":1,"quantidade_total":10,"reservas":[{"id":1,"quantidade":2}]}]"#.as_slice(),
        br#"[{"produto_id":1,"quantidade_total":10,"reservas":[{"id":1,"quantidade":2,"ativa":1}]}]"#,
        br#"[{"produto_id":1,"quantidade_total":10,"reservas":[],"scope":2}]"#,
        br#"[{"produto_id":1,"quantidade_total":10,"reservas":[],"reservas":[]}]"#,
    ] {
        assert_eq!(raw(&mut gate, "/disponivel", body), Err(DispatchError::InvalidInput));
    }
}
