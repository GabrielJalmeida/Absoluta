//! Exercise the actual checked domain bridge. The ignored tests explicitly
//! require the separately built, trusted worker executable.
use super::*;
use crate::contract::DOMAIN_ROUTES;
use absoluta_core::backend_codec::CodecLimits;
use absoluta_core::backend_project::ModuleProject;
use std::io::{ErrorKind, Read};
use std::net::TcpListener;
use std::path::PathBuf;
use std::thread::{self, JoinHandle};
use std::time::Duration;

fn project() -> ModuleProject {
    let source = include_str!("../../fixtures/domain_http.abs");
    let exports: Vec<_> = DOMAIN_ROUTES.iter().map(|route| route.root).collect();
    ModuleProject::load_with("estoque", &exports, |name, limit| {
        (name == "estoque.abs" && source.len() <= limit).then(|| source.as_bytes().to_vec())
    })
    .unwrap()
}

fn bridge<'a>(
    project: &'a ModuleProject,
    worker: PathBuf,
    config: FixtureConfig,
    scope: FixtureScope,
) -> PostgresProbeGateway<'a> {
    let gateway =
        DomainGateway::boot_manifest(project, &DOMAIN_ROUTES, CodecLimits::default()).unwrap();
    PostgresProbeGateway::new(gateway, ConnectionPort::new(worker).unwrap(), config, scope)
}

fn fake_config(port: u16) -> FixtureConfig {
    FixtureConfig::new(port, "synthetic-host-only".to_owned()).unwrap()
}

fn worker() -> PathBuf {
    PathBuf::from(std::env::var_os("ABS_PG_HOST_WORKER").expect("trusted worker path required"))
}

fn later() -> Instant {
    Instant::now() + Duration::from_secs(5)
}

fn reaped(gate: &PostgresProbeGateway<'_>, count: u64) {
    assert_eq!(
        gate.counters(),
        PortCounters {
            started: count,
            reaped: count
        }
    );
    assert!(!gate.occupied());
}

#[test]
fn preflight_and_drain_do_not_spawn_or_enable_business_dispatch() {
    let project = project();
    let mut gate = bridge(
        &project,
        std::env::current_exe().unwrap(),
        fake_config(1),
        FixtureScope::A,
    );
    let token = CancellationToken::new();
    assert_eq!(
        gate.check(&token, Instant::now()),
        ProbeOutcome::Control(ControlExit::DeadlineExceeded)
    );
    token.cancel();
    assert_eq!(
        gate.check(&token, Instant::now()),
        ProbeOutcome::Control(ControlExit::Cancelled)
    );
    reaped(&gate, 0);
    gate.begin_drain();
    assert_eq!(gate.lifecycle(), Lifecycle::Draining);
    assert_eq!(
        gate.check(&CancellationToken::new(), later()),
        ProbeOutcome::NotReady
    );
    assert!(gate.try_stop());
    assert_eq!(gate.lifecycle(), Lifecycle::Stopped);
    assert_eq!(
        gate.check(&CancellationToken::new(), later()),
        ProbeOutcome::NotReady
    );
    assert!(gate.try_stop());
    reaped(&gate, 0);
}

// Accept the real worker's socket, then either close immediately or consume
// bytes without responding. The accepted socket must actually close/reset.
fn peer(stall: bool, cancellation: Option<CancellationToken>) -> (u16, JoinHandle<bool>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    listener.set_nonblocking(true).unwrap();
    let handle = thread::spawn(move || {
        let until = Instant::now() + Duration::from_secs(8);
        let mut socket = loop {
            match listener.accept() {
                Ok((socket, _)) => break socket,
                Err(error) if error.kind() == ErrorKind::WouldBlock && Instant::now() < until => {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(_) => return false,
            }
        };
        if !stall {
            return true;
        }
        socket.set_nonblocking(false).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_millis(100)))
            .unwrap();
        if let Some(token) = cancellation {
            token.cancel();
        }
        let mut bytes = [0; 1024];
        while Instant::now() < until {
            match socket.read(&mut bytes) {
                Ok(0) => return true,
                Ok(_) => {}
                Err(error)
                    if matches!(
                        error.kind(),
                        ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted
                    ) =>
                {
                    return true;
                }
                Err(error)
                    if matches!(
                        error.kind(),
                        ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                    ) => {}
                Err(_) => return false,
            }
        }
        false
    });
    (port, handle)
}

#[test]
#[ignore = "requires trusted separately built PostgreSQL worker"]
fn synthetic_abrupt_disconnect_is_not_readiness() {
    let project = project();
    let (number, server) = peer(false, None);
    let mut gate = bridge(&project, worker(), fake_config(number), FixtureScope::A);
    assert_eq!(
        gate.check(&CancellationToken::new(), later()),
        ProbeOutcome::Connection(CheckOutcome::DatabaseUnavailable)
    );
    assert!(server.join().unwrap());
    reaped(&gate, 1);
    assert!(gate.try_stop());
}

#[test]
#[ignore = "requires trusted separately built PostgreSQL worker"]
fn synthetic_stalled_handshake_obeys_original_deadline() {
    let project = project();
    let (number, server) = peer(true, None);
    let mut gate = bridge(&project, worker(), fake_config(number), FixtureScope::A);
    let start = Instant::now();
    assert_eq!(
        gate.check(&CancellationToken::new(), start + Duration::from_secs(2)),
        ProbeOutcome::Control(ControlExit::DeadlineExceeded)
    );
    assert!(start.elapsed() < Duration::from_secs(5));
    assert!(server.join().unwrap());
    reaped(&gate, 1);
    assert!(gate.try_stop());
}

#[test]
#[ignore = "requires trusted separately built PostgreSQL worker"]
fn synthetic_host_token_cancel_after_accept_reaps_worker() {
    let project = project();
    let token = CancellationToken::new();
    let (number, server) = peer(true, Some(token.clone()));
    let mut gate = bridge(&project, worker(), fake_config(number), FixtureScope::B);
    assert_eq!(
        gate.check(&token, later()),
        ProbeOutcome::Control(ControlExit::Cancelled)
    );
    assert!(server.join().unwrap());
    reaped(&gate, 1);
    assert!(gate.recover());
    assert!(gate.try_stop());
}

#[test]
#[ignore = "requires disposable PostgreSQL fixture and trusted worker"]
fn real_fixed_scopes_and_no_cached_readiness() {
    let project = project();
    for scope in [FixtureScope::A, FixtureScope::B] {
        let mut gate = bridge(
            &project,
            worker(),
            FixtureConfig::from_fixture_env().unwrap(),
            scope,
        );
        for _ in 0..2 {
            assert_eq!(
                gate.check(&CancellationToken::new(), later()),
                ProbeOutcome::Ready
            );
        }
        reaped(&gate, 2);
        assert!(gate.try_stop());
    }
    let config = FixtureConfig::from_fixture_env().unwrap();
    let mut gate = bridge(
        &project,
        worker(),
        fake_config(config.fixture_port()),
        FixtureScope::A,
    );
    assert_eq!(
        gate.check(&CancellationToken::new(), later()),
        ProbeOutcome::Connection(CheckOutcome::DatabaseUnavailable)
    );
    reaped(&gate, 1);
    assert!(gate.try_stop());
}

fn storage_row(
    id: i64,
    ordinal: i64,
    name: &str,
    quantity: i64,
) -> absoluta_postgres_port::snapshot::ProductRow {
    absoluta_postgres_port::snapshot::ProductRow {
        id,
        ordinal,
        name: name.to_owned(),
        quantity,
    }
}

#[test]
fn preflight_mapping_exact_roundtrip_through_checked_listar() {
    use absoluta_core::RuntimeLimits;
    use absoluta_core::backend_control::InvocationControl;
    use absoluta_core::backend_domain::DomainReturn;
    let project = project();
    let gate = bridge(
        &project,
        std::env::current_exe().unwrap(),
        fake_config(1),
        FixtureScope::A,
    );
    let mapper = gate.product_mapper().unwrap();
    let runtime = RuntimeLimits::default();
    let token = CancellationToken::new();
    let deadline = later();
    let name = "  ação\0🚀  ";
    let value = mapper
        .decode_rows(
            vec![
                storage_row(i64::MAX, 2, name, i64::MAX),
                storage_row(2, 9, "  ", 0),
            ],
            runtime,
            &token,
            deadline,
        )
        .unwrap();
    let control = InvocationControl::new(token.clone(), deadline);
    let result = project
        .invoke_domain_export(
            "estoque",
            "estoque",
            "listar",
            vec![value],
            runtime,
            &control,
        )
        .unwrap()
        .outcome
        .unwrap();
    let DomainReturn::Value(returned) = result else {
        panic!("expected checked list");
    };
    assert_eq!(
        mapper
            .encode_rows(&returned, runtime, &token, deadline)
            .unwrap(),
        vec![
            storage_row(i64::MAX, 0, name, i64::MAX),
            storage_row(2, 1, "  ", 0)
        ]
    );
    reaped(&gate, 0);
}

#[test]
fn preflight_mapping_rejects_foreign_project_even_with_same_model_name() {
    use absoluta_core::RuntimeLimits;
    let a = project();
    let b = project();
    let gate_a = bridge(
        &a,
        std::env::current_exe().unwrap(),
        fake_config(1),
        FixtureScope::A,
    );
    let gate_b = bridge(
        &b,
        std::env::current_exe().unwrap(),
        fake_config(1),
        FixtureScope::B,
    );
    let a = gate_a.product_mapper().unwrap();
    let b = gate_b.product_mapper().unwrap();
    let runtime = RuntimeLimits::default();
    let token = CancellationToken::new();
    for rows in [vec![], vec![storage_row(1, 0, "A", 1)]] {
        let foreign = b.decode_rows(rows, runtime, &token, later()).unwrap();
        assert_eq!(
            a.encode_rows(&foreign, runtime, &token, later()),
            Err(MappingError::IncompatibleSchema)
        );
    }
    reaped(&gate_a, 0);
    reaped(&gate_b, 0);
}

#[test]
fn preflight_mapping_rejects_invalid_storage_and_tight_runtime_limits() {
    use absoluta_core::RuntimeLimits;
    let project = project();
    let gate = bridge(
        &project,
        std::env::current_exe().unwrap(),
        fake_config(1),
        FixtureScope::A,
    );
    let mapper = gate.product_mapper().unwrap();
    let runtime = RuntimeLimits {
        max_list_items: 10,
        max_total_list_items: 2,
        max_text_bytes: 4,
        max_total_text_bytes: 6,
        ..RuntimeLimits::default()
    };
    let token = CancellationToken::new();
    for (rows, expected) in [
        (vec![storage_row(0, 0, "a", 1)], MappingError::InvalidData),
        (
            vec![storage_row(1, 1000, "a", 1)],
            MappingError::InvalidData,
        ),
        (vec![storage_row(1, 0, "", 1)], MappingError::InvalidData),
        (vec![storage_row(1, 0, "a", -1)], MappingError::InvalidData),
        (
            vec![storage_row(1, 0, "a", 1), storage_row(1, 1, "b", 1)],
            MappingError::InvalidData,
        ),
        (
            vec![storage_row(1, 2, "a", 1), storage_row(2, 1, "b", 1)],
            MappingError::InvalidData,
        ),
        (vec![storage_row(1, 0, "abcde", 1)], MappingError::NameLimit),
        (
            vec![storage_row(1, 0, "abcd", 1), storage_row(2, 1, "abc", 1)],
            MappingError::TotalTextLimit,
        ),
        (
            vec![
                storage_row(1, 0, "a", 1),
                storage_row(2, 1, "b", 1),
                storage_row(3, 2, "c", 1),
            ],
            MappingError::RowLimit,
        ),
    ] {
        assert_eq!(
            mapper
                .decode_rows(rows, runtime, &token, later())
                .unwrap_err(),
            expected
        );
    }
    let value = mapper
        .decode_rows(
            vec![storage_row(1, 0, "abcd", 1), storage_row(2, 1, "é", 0)],
            runtime,
            &token,
            later(),
        )
        .unwrap();
    assert_eq!(ProductMapper::limits(runtime).rows(), 2);
    assert_eq!(
        mapper
            .encode_rows(&value, runtime, &token, later())
            .unwrap()
            .len(),
        2
    );
    let tight = RuntimeLimits {
        max_total_text_bytes: 5,
        ..runtime
    };
    assert_eq!(
        mapper.encode_rows(&value, tight, &token, later()),
        Err(MappingError::TotalTextLimit)
    );
}

#[test]
fn preflight_mapping_rejects_missing_registry_and_invalid_nominal_rows() {
    use absoluta_core::RuntimeLimits;
    use absoluta_core::backend_compound::DataValue;
    use absoluta_core::backend_contract::ScalarValue;
    use absoluta_core::backend_control::InvocationControl;
    use absoluta_core::backend_domain::{AtomValue, DomainValue, ModelKind};
    use absoluta_core::backend_model::{FieldValue, ModelValue, NamedField};
    let project = project();
    let gate = bridge(
        &project,
        std::env::current_exe().unwrap(),
        fake_config(1),
        FixtureScope::A,
    );
    let mapper = gate.product_mapper().unwrap();
    let runtime = RuntimeLimits::default();
    let token = CancellationToken::new();
    let empty = mapper
        .decode_rows(vec![], runtime, &token, later())
        .unwrap();
    let DomainValue::Atom(AtomValue::ModelList { element, .. }) = empty else {
        panic!("expected list")
    };
    let no_registry = DomainValue::Atom(AtomValue::ModelList {
        element: ModelKind::new(element.schema()),
        items: vec![],
    });
    assert_eq!(
        mapper.encode_rows(&no_registry, runtime, &token, later()),
        Err(MappingError::IncompatibleSchema)
    );
    let make = |id: i64, registry| {
        let control = InvocationControl::new(token.clone(), later());
        let named = |name: &str, value| NamedField {
            name: name.to_owned(),
            value: FieldValue::Data(DataValue::Scalar(value)),
        };
        ModelValue::construct_named_in(
            element.schema(),
            registry,
            vec![
                named("id", ScalarValue::Int(id)),
                named("nome", ScalarValue::Text("A".to_owned())),
                named("quantidade", ScalarValue::Int(1)),
            ],
            runtime,
            &control,
        )
        .unwrap()
    };
    let missing = DomainValue::Atom(AtomValue::ModelList {
        element,
        items: vec![make(1, None)],
    });
    assert_eq!(
        mapper.encode_rows(&missing, runtime, &token, later()),
        Err(MappingError::IncompatibleSchema)
    );
    let invalid = DomainValue::Atom(AtomValue::ModelList {
        element,
        items: vec![make(0, element.registry())],
    });
    assert_eq!(
        mapper.encode_rows(&invalid, runtime, &token, later()),
        Err(MappingError::InvalidData)
    );
    let duplicate = DomainValue::Atom(AtomValue::ModelList {
        element,
        items: vec![make(1, element.registry()), make(1, element.registry())],
    });
    assert_eq!(
        mapper.encode_rows(&duplicate, runtime, &token, later()),
        Err(MappingError::InvalidData)
    );
}

#[test]
fn preflight_mapping_cancel_deadline_and_empty_snapshot() {
    use absoluta_core::RuntimeLimits;
    let project = project();
    let gate = bridge(
        &project,
        std::env::current_exe().unwrap(),
        fake_config(1),
        FixtureScope::A,
    );
    let mapper = gate.product_mapper().unwrap();
    let runtime = RuntimeLimits {
        max_list_items: 0,
        max_total_list_items: 0,
        max_text_bytes: 0,
        max_total_text_bytes: 0,
        ..RuntimeLimits::default()
    };
    let token = CancellationToken::new();
    let empty = mapper
        .decode_rows(vec![], runtime, &token, later())
        .unwrap();
    assert!(
        mapper
            .encode_rows(&empty, runtime, &token, later())
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        mapper
            .decode_rows(vec![], runtime, &token, Instant::now())
            .unwrap_err(),
        MappingError::Control(ControlExit::DeadlineExceeded)
    );
    token.cancel();
    assert_eq!(
        mapper
            .decode_rows(vec![], runtime, &token, Instant::now())
            .unwrap_err(),
        MappingError::Control(ControlExit::Cancelled)
    );
    assert_eq!(
        mapper.encode_rows(&empty, runtime, &token, later()),
        Err(MappingError::Control(ControlExit::Cancelled))
    );
    reaped(&gate, 0);
}

#[test]
fn preflight_read_snapshot_control_and_drain_never_spawn() {
    use absoluta_core::RuntimeLimits;
    let project = project();
    let mut gate = bridge(
        &project,
        std::env::current_exe().unwrap(),
        fake_config(1),
        FixtureScope::A,
    );
    let token = CancellationToken::new();
    let runtime = RuntimeLimits::default();
    assert_eq!(
        gate.read_product_snapshot(runtime, &token, Instant::now())
            .unwrap_err(),
        ProductReadError::Control(ControlExit::DeadlineExceeded)
    );
    token.cancel();
    assert_eq!(
        gate.read_product_snapshot(runtime, &token, later())
            .unwrap_err(),
        ProductReadError::Control(ControlExit::Cancelled)
    );
    gate.begin_drain();
    assert_eq!(
        gate.read_product_snapshot(runtime, &CancellationToken::new(), later())
            .unwrap_err(),
        ProductReadError::NotReady
    );
    assert!(gate.try_stop());
    reaped(&gate, 0);
}

#[test]
#[ignore = "requires trusted separately built PostgreSQL worker"]
fn synthetic_read_cancel_closes_connection_and_reaps_reader() {
    use absoluta_core::RuntimeLimits;
    let token = CancellationToken::new();
    let (number, server) = peer(true, Some(token.clone()));
    let project = project();
    let mut gate = bridge(&project, worker(), fake_config(number), FixtureScope::B);
    assert_eq!(
        gate.read_product_snapshot(RuntimeLimits::default(), &token, later())
            .unwrap_err(),
        ProductReadError::Control(ControlExit::Cancelled)
    );
    assert!(server.join().unwrap());
    reaped(&gate, 1);
}

#[test]
#[ignore = "requires disposable PostgreSQL fixture with controlled bridge seed"]
fn real_read_snapshot_reconstructs_checked_products_and_preserves_scope() {
    use absoluta_core::RuntimeLimits;
    let project = project();
    let token = CancellationToken::new();
    let runtime = RuntimeLimits::default();
    for (scope, name, quantity) in [
        (FixtureScope::A, "A\0", i64::MAX),
        (FixtureScope::B, "B", 2),
    ] {
        let config = FixtureConfig::from_fixture_env().unwrap();
        let mut gate = bridge(&project, worker(), config, scope);
        let deadline = later();
        let value = gate
            .read_product_snapshot(runtime, &token, deadline)
            .unwrap();
        let mapper = gate.product_mapper().unwrap();
        assert_eq!(
            mapper
                .encode_rows(&value, runtime, &token, deadline)
                .unwrap(),
            vec![storage_row(i64::MAX, 0, name, quantity)]
        );
        let runtime = RuntimeLimits {
            max_total_list_items: 0,
            ..runtime
        };
        assert_eq!(
            gate.read_product_snapshot(runtime, &token, later())
                .unwrap_err(),
            ProductReadError::Connection(ReadError::RowLimit)
        );
        reaped(&gate, 2);
        assert!(gate.try_stop());
    }
}

fn transition_request<'a>(path: &'a str, body: &'a [u8]) -> Request<'a> {
    Request {
        method: Method::Post,
        path,
        content_type: Some("application/json"),
        body,
    }
}

#[test]
fn preflight_transition_rejects_unapproved_route_and_invalid_inputs_without_spawn() {
    let project = project();
    let mut gate = bridge(
        &project,
        std::env::current_exe().unwrap(),
        fake_config(1),
        FixtureScope::A,
    );
    let runtime = RuntimeLimits::default();
    let token = CancellationToken::new();
    for (request, error) in [
        (
            transition_request("/produtos/listar", b"[]"),
            DispatchError::NotFound,
        ),
        (
            transition_request("/produto", b"[]"),
            DispatchError::NotFound,
        ),
        (
            transition_request(
                "/produtos/criar",
                br#"[[],{"id":1,"nome":"A","quantidade":1}]"#,
            ),
            DispatchError::InvalidInput,
        ),
        (
            transition_request(
                "/produtos/criar",
                br#"[{"id":1,"id":2,"nome":"A","quantidade":1}]"#,
            ),
            DispatchError::InvalidInput,
        ),
        (
            transition_request("/produtos/excluir", br#"["1"]"#),
            DispatchError::InvalidInput,
        ),
        (
            Request {
                method: Method::Get,
                ..transition_request("/produtos/criar", b"[]")
            },
            DispatchError::MethodNotAllowed,
        ),
        (
            Request {
                content_type: None,
                ..transition_request("/produtos/criar", b"[]")
            },
            DispatchError::UnsupportedMediaType,
        ),
    ] {
        assert_eq!(
            gate.transition_product(request, runtime, &token, later()),
            Err(ProductTransitionError::Gateway(error))
        );
    }
    assert_eq!(
        gate.transition_product(
            transition_request("/produtos/excluir", b"[1]"),
            runtime,
            &token,
            Instant::now()
        ),
        Err(ProductTransitionError::Control(
            ControlExit::DeadlineExceeded
        ))
    );
    token.cancel();
    assert_eq!(
        gate.transition_product(
            transition_request("/produtos/excluir", b"[1]"),
            runtime,
            &token,
            later()
        ),
        Err(ProductTransitionError::Control(ControlExit::Cancelled))
    );
    gate.begin_drain();
    assert_eq!(
        gate.transition_product(
            transition_request("/produtos/excluir", b"[1]"),
            runtime,
            &CancellationToken::new(),
            later()
        ),
        Err(ProductTransitionError::NotReady)
    );
    assert!(!gate.writes_blocked());
    reaped(&gate, 0);
}

#[test]
#[ignore = "requires trusted separately built PostgreSQL worker"]
fn synthetic_transition_cancel_before_commit_closes_connection() {
    let token = CancellationToken::new();
    let (number, server) = peer(true, Some(token.clone()));
    let project = project();
    let mut gate = bridge(&project, worker(), fake_config(number), FixtureScope::A);
    assert_eq!(
        gate.transition_product(
            transition_request("/produtos/excluir", b"[1]"),
            RuntimeLimits::default(),
            &token,
            later()
        ),
        Err(ProductTransitionError::Control(ControlExit::Cancelled))
    );
    assert!(server.join().unwrap());
    assert!(!gate.writes_blocked());
    reaped(&gate, 1);
}

fn fixture_rows(
    gate: &mut PostgresProbeGateway<'_>,
) -> Vec<absoluta_postgres_port::snapshot::ProductRow> {
    let token = CancellationToken::new();
    let runtime = RuntimeLimits::default();
    let deadline = later();
    let mapper = gate.product_mapper().unwrap();
    let value = gate
        .read_product_snapshot(runtime, &token, deadline)
        .unwrap();
    mapper
        .encode_rows(&value, runtime, &token, deadline)
        .unwrap()
}

fn fixture_transition(
    gate: &mut PostgresProbeGateway<'_>,
    path: &str,
    body: &[u8],
) -> serde_json::Value {
    let reply = gate
        .transition_product(
            transition_request(path, body),
            RuntimeLimits::default(),
            &CancellationToken::new(),
            later(),
        )
        .unwrap();
    serde_json::from_slice(&reply).unwrap()
}

#[test]
#[ignore = "requires disposable PostgreSQL fixture with controlled bridge seed"]
fn real_transition_checked_rules_commit_fail_rollback_and_reopen() {
    let project = project();
    let cfg = || FixtureConfig::from_fixture_env().unwrap();
    let mut gate = bridge(&project, worker(), cfg(), FixtureScope::A);
    let mut other = bridge(&project, worker(), cfg(), FixtureScope::B);
    let original_a = vec![storage_row(i64::MAX, 0, "A\0", i64::MAX)];
    let original_b = vec![storage_row(i64::MAX, 0, "B", 2)];
    assert_eq!(fixture_rows(&mut gate), original_a);
    let body = br#"[{"id":1,"nome":"caderno","quantidade":4}]"#;
    let created = fixture_transition(&mut gate, "/produtos/criar", body);
    assert_eq!(created["ok"][1]["quantidade"], 4);
    assert_eq!(
        fixture_transition(&mut gate, "/produtos/criar", body),
        serde_json::json!({"fail":"produto duplicado"})
    );
    assert_eq!(
        fixture_transition(
            &mut gate,
            "/produtos/atualizar",
            br#"[{"id":1,"nome":"caderno","quantidade":-1}]"#
        ),
        serde_json::json!({"fail":"quantidade nao pode ser negativa"})
    );
    assert_eq!(
        fixture_transition(&mut gate, "/produtos/excluir", b"[999]"),
        serde_json::json!({"fail":"produto nao encontrado"})
    );
    // No in-memory publication even on successful DB-backed transition.
    let reply = gate
        .gateway
        .dispatch(
            transition_request("/produtos/listar", b"[]"),
            &CancellationToken::new(),
            later(),
        )
        .unwrap();
    assert_eq!(reply, Reply::Value(b"[]".to_vec()));
    assert!(gate.try_stop());
    let mut reopened = bridge(&project, worker(), cfg(), FixtureScope::A);
    assert_eq!(
        fixture_rows(&mut reopened),
        vec![
            storage_row(i64::MAX, 0, "A\0", i64::MAX),
            storage_row(1, 1, "caderno", 4)
        ]
    );
    let updated = fixture_transition(
        &mut reopened,
        "/produtos/atualizar",
        br#"[{"id":1,"nome":"novo","quantidade":7}]"#,
    );
    assert_eq!(updated["ok"][1]["nome"], "novo");
    assert_eq!(updated["ok"][1]["quantidade"], 7);
    let deleted = fixture_transition(&mut reopened, "/produtos/excluir", b"[1]");
    assert_eq!(deleted["ok"].as_array().unwrap().len(), 1);
    assert_eq!(fixture_rows(&mut reopened), original_a);
    assert_eq!(fixture_rows(&mut other), original_b);
    reaped(&gate, 5);
    reaped(&reopened, 4);
    reaped(&other, 1);
}

#[test]
#[ignore = "requires disposable PostgreSQL fixture with controlled bridge seed"]
fn real_transition_response_limit_rolls_back_before_dml() {
    let project = project();
    let cfg = || FixtureConfig::from_fixture_env().unwrap();
    let codec = CodecLimits {
        max_response_bytes: 8,
        ..CodecLimits::default()
    };
    let gateway = DomainGateway::boot_manifest(&project, &DOMAIN_ROUTES, codec).unwrap();
    let mut small = PostgresProbeGateway::new(
        gateway,
        ConnectionPort::new(worker()).unwrap(),
        cfg(),
        FixtureScope::A,
    );
    assert_eq!(
        small.transition_product(
            transition_request(
                "/produtos/criar",
                br#"[{"id":3,"nome":"too big","quantidade":1}]"#
            ),
            RuntimeLimits::default(),
            &CancellationToken::new(),
            later()
        ),
        Err(ProductTransitionError::Gateway(
            DispatchError::ResponseTooLarge
        ))
    );
    reaped(&small, 1);
    let mut observer = bridge(&project, worker(), cfg(), FixtureScope::A);
    assert_eq!(
        fixture_rows(&mut observer),
        vec![storage_row(i64::MAX, 0, "A\0", i64::MAX)]
    );
    assert!(!small.writes_blocked());
    reaped(&observer, 1);
}

#[test]
#[ignore = "requires disposable PostgreSQL fixture and isolated commit-loss worker"]
fn real_transition_commit_confirmed_by_database_but_response_lost_to_host() {
    let project = project();
    let cfg = || FixtureConfig::from_fixture_env().unwrap();
    let fault = PathBuf::from(
        std::env::var_os("ABS_PG_HOST_TX_LOSS_WORKER")
            .expect("isolated commit-loss worker required"),
    );
    let mut gate = bridge(&project, fault, cfg(), FixtureScope::A);
    let request = || {
        transition_request(
            "/produtos/criar",
            br#"[{"id":2,"nome":"lost acknowledgement","quantidade":9}]"#,
        )
    };
    assert!(matches!(
        gate.transition_product(
            request(),
            RuntimeLimits::default(),
            &CancellationToken::new(),
            later()
        ),
        Err(ProductTransitionError::CommitUnknown(_))
    ));
    assert!(gate.writes_blocked());
    assert_eq!(
        gate.dispatch_persistent(
            Request {
                method: Method::Get,
                path: HEALTH_PATH,
                content_type: None,
                body: &[]
            },
            RuntimeLimits::default(),
            &CancellationToken::new(),
            later()
        ),
        Err(PersistentDispatchError::Write(
            ProductTransitionError::WritesBlocked
        ))
    );
    reaped(&gate, 1);
    assert_eq!(
        gate.transition_product(
            request(),
            RuntimeLimits::default(),
            &CancellationToken::new(),
            later()
        ),
        Err(ProductTransitionError::WritesBlocked)
    );
    assert!(gate.recover());
    assert!(gate.writes_blocked());
    reaped(&gate, 1);
    // Independent ordinary gateway observes that the real PostgreSQL commit
    // happened. This is lost host delivery, not a lost database COMMIT ACK.
    let mut observer = bridge(&project, worker(), cfg(), FixtureScope::A);
    assert_eq!(
        fixture_rows(&mut observer),
        vec![
            storage_row(i64::MAX, 0, "A\0", i64::MAX),
            storage_row(2, 1, "lost acknowledgement", 9)
        ]
    );
    // Explicit test fixture cleanup, not retry of the ambiguous operation.
    let deleted = fixture_transition(&mut observer, "/produtos/excluir", b"[2]");
    assert_eq!(deleted["ok"].as_array().unwrap().len(), 1);
    reaped(&observer, 2);
}

#[test]
fn preflight_persistent_dispatch_rejects_bad_routes_and_list_args_before_spawn() {
    let project = project();
    let mut gate = bridge(
        &project,
        std::env::current_exe().unwrap(),
        fake_config(1),
        FixtureScope::A,
    );
    let runtime = RuntimeLimits::default();
    let token = CancellationToken::new();
    for (request, error) in [
        (
            transition_request("/produto", b"[]"),
            DispatchError::NotFound,
        ),
        (
            transition_request("/produtos/listar", b"[1]"),
            DispatchError::InvalidInput,
        ),
        (
            Request {
                method: Method::Get,
                ..transition_request("/produtos/listar", b"[]")
            },
            DispatchError::MethodNotAllowed,
        ),
        (
            Request {
                content_type: None,
                ..transition_request("/produtos/listar", b"[]")
            },
            DispatchError::UnsupportedMediaType,
        ),
        (
            Request {
                method: Method::Get,
                path: HEALTH_PATH,
                content_type: None,
                body: b"[]",
            },
            DispatchError::UnexpectedBody,
        ),
        (
            transition_request(HEALTH_PATH, b"[]"),
            DispatchError::MethodNotAllowed,
        ),
    ] {
        assert_eq!(
            gate.dispatch_persistent(request, runtime, &token, later()),
            Err(PersistentDispatchError::Gateway(error))
        );
    }
    assert_eq!(
        gate.dispatch_persistent(
            transition_request("/produtos/criar", b"[]"),
            runtime,
            &token,
            later()
        ),
        Err(PersistentDispatchError::Write(
            ProductTransitionError::Gateway(DispatchError::InvalidInput)
        ))
    );
    assert_eq!(
        gate.dispatch_persistent(
            transition_request("/produtos/listar", b"[]"),
            runtime,
            &token,
            Instant::now()
        ),
        Err(PersistentDispatchError::Gateway(DispatchError::Control(
            ControlExit::DeadlineExceeded
        )))
    );
    token.cancel();
    assert_eq!(
        gate.dispatch_persistent(
            transition_request("/produtos/listar", b"[]"),
            runtime,
            &token,
            later()
        ),
        Err(PersistentDispatchError::Gateway(DispatchError::Control(
            ControlExit::Cancelled
        )))
    );
    gate.begin_drain();
    assert_eq!(
        gate.dispatch_persistent(
            transition_request("/produtos/listar", b"[]"),
            runtime,
            &CancellationToken::new(),
            later()
        ),
        Err(PersistentDispatchError::Gateway(DispatchError::NotReady))
    );
    assert!(gate.try_stop());
    reaped(&gate, 0);
}

#[test]
#[ignore = "requires trusted separately built PostgreSQL worker"]
fn synthetic_persistent_list_cancel_does_not_publish() {
    let token = CancellationToken::new();
    let (number, server) = peer(true, Some(token.clone()));
    let project = project();
    let mut gate = bridge(&project, worker(), fake_config(number), FixtureScope::A);
    assert_eq!(
        gate.dispatch_persistent(
            transition_request("/produtos/listar", b"[]"),
            RuntimeLimits::default(),
            &token,
            later()
        ),
        Err(PersistentDispatchError::Read(ProductReadError::Control(
            ControlExit::Cancelled
        )))
    );
    assert!(server.join().unwrap());
    reaped(&gate, 1);
}

#[test]
#[ignore = "requires trusted separately built PostgreSQL worker"]
fn synthetic_persistent_list_unavailable_never_falls_back_to_memory() {
    let (number, server) = peer(false, None);
    let project = project();
    let mut gate = bridge(&project, worker(), fake_config(number), FixtureScope::A);
    assert!(matches!(
        gate.dispatch_persistent(
            transition_request("/produtos/listar", b"[]"),
            RuntimeLimits::default(),
            &CancellationToken::new(),
            later()
        ),
        Err(PersistentDispatchError::Read(_))
    ));
    assert!(server.join().unwrap());
    reaped(&gate, 1);
}

#[test]
#[ignore = "requires disposable PostgreSQL fixture with controlled bridge seed"]
fn real_persistent_list_enforces_storage_and_response_limits() {
    let project = project();
    let cfg = || FixtureConfig::from_fixture_env().unwrap();
    let codec = CodecLimits {
        max_response_bytes: 8,
        ..CodecLimits::default()
    };
    let gateway = DomainGateway::boot_manifest(&project, &DOMAIN_ROUTES, codec).unwrap();
    let mut small = PostgresProbeGateway::new(
        gateway,
        ConnectionPort::new(worker()).unwrap(),
        cfg(),
        FixtureScope::A,
    );
    assert_eq!(
        small.dispatch_persistent(
            transition_request("/produtos/listar", b"[]"),
            RuntimeLimits::default(),
            &CancellationToken::new(),
            later()
        ),
        Err(PersistentDispatchError::Gateway(
            DispatchError::ResponseTooLarge
        ))
    );
    let runtime = RuntimeLimits {
        max_total_list_items: 0,
        ..RuntimeLimits::default()
    };
    assert_eq!(
        small.dispatch_persistent(
            transition_request("/produtos/listar", b"[]"),
            runtime,
            &CancellationToken::new(),
            later()
        ),
        Err(PersistentDispatchError::Read(ProductReadError::Connection(
            ReadError::RowLimit
        )))
    );
    reaped(&small, 2);
    assert!(!small.writes_blocked());
}

fn persistent_rpc(
    gate: &mut PostgresProbeGateway<'_>,
    path: &str,
    request: &[u8],
) -> serde_json::Value {
    let reply = gate
        .dispatch_persistent(
            transition_request(path, request),
            RuntimeLimits::default(),
            &CancellationToken::new(),
            later(),
        )
        .unwrap();
    let Reply::Value(body) = reply else {
        panic!("expected value");
    };
    serde_json::from_slice(&body).unwrap()
}

fn restart_initial_a() -> serde_json::Value {
    serde_json::json!([{"id":i64::MAX,"nome":"A\0","quantidade":i64::MAX}])
}

fn restart_created_a() -> serde_json::Value {
    serde_json::json!([
        {"id":i64::MAX,"nome":"A\0","quantidade":i64::MAX},
        {"id":7001,"nome":"ação\0🚀","quantidade":4},
        {"id":7002,"nome":"  B  ","quantidade":0}
    ])
}

fn restart_updated_a() -> serde_json::Value {
    serde_json::json!([
        {"id":i64::MAX,"nome":"A\0","quantidade":i64::MAX},
        {"id":7001,"nome":"atualizado","quantidade":7}
    ])
}

fn restart_assert_scope_b(project: &ModuleProject) {
    let mut other = bridge(
        project,
        worker(),
        FixtureConfig::from_fixture_env().unwrap(),
        FixtureScope::B,
    );
    assert_eq!(
        persistent_rpc(&mut other, "/produtos/listar", b"[]"),
        serde_json::json!([{"id":i64::MAX,"nome":"B","quantidade":2}])
    );
    assert!(other.try_stop());
    reaped(&other, 1);
}

// Each restart_* case is run by a separate cargo test process, in this
// explicit order, with service restarts between stages in the workflow.
// They are not part of the real_* batch and must not be run out of order.
#[test]
#[ignore = "restart sequence stage 1, disposable PostgreSQL only"]
fn restart_create_before_database_restart() {
    let project = project();
    let mut gate = bridge(
        &project,
        worker(),
        FixtureConfig::from_fixture_env().unwrap(),
        FixtureScope::A,
    );
    assert_eq!(
        gate.dispatch_persistent(
            Request {
                method: Method::Get,
                path: HEALTH_PATH,
                content_type: None,
                body: &[]
            },
            RuntimeLimits::default(),
            &CancellationToken::new(),
            later()
        ),
        Ok(Reply::Healthy)
    );
    assert_eq!(
        persistent_rpc(&mut gate, "/produtos/listar", b"[]"),
        restart_initial_a()
    );
    let first = br#"[{"id":7001,"nome":"a\u00e7\u00e3o\u0000\ud83d\ude80","quantidade":4}]"#;
    assert_eq!(
        persistent_rpc(&mut gate, "/produtos/criar", first)["ok"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        persistent_rpc(
            &mut gate,
            "/produtos/criar",
            br#"[{"id":7002,"nome":"  B  ","quantidade":0}]"#
        ),
        serde_json::json!({"ok":restart_created_a()})
    );
    assert_eq!(
        persistent_rpc(&mut gate, "/produtos/criar", first),
        serde_json::json!({"fail":"produto duplicado"})
    );
    assert_eq!(
        persistent_rpc(&mut gate, "/produtos/listar", b"[]"),
        restart_created_a()
    );
    restart_assert_scope_b(&project);
    assert!(gate.try_stop());
    reaped(&gate, 6);
}

#[test]
#[ignore = "restart sequence stage 2, disposable PostgreSQL only"]
fn restart_verify_created_then_update_and_delete() {
    let project = project();
    let mut gate = bridge(
        &project,
        worker(),
        FixtureConfig::from_fixture_env().unwrap(),
        FixtureScope::A,
    );
    assert_eq!(
        persistent_rpc(&mut gate, "/produtos/listar", b"[]"),
        restart_created_a()
    );
    assert_eq!(
        persistent_rpc(
            &mut gate,
            "/produtos/atualizar",
            br#"[{"id":7001,"nome":"atualizado","quantidade":7}]"#
        )["ok"][1]["quantidade"],
        7
    );
    assert_eq!(
        persistent_rpc(&mut gate, "/produtos/excluir", b"[7002]"),
        serde_json::json!({"ok":restart_updated_a()})
    );
    assert_eq!(
        persistent_rpc(&mut gate, "/produtos/excluir", b"[7002]"),
        serde_json::json!({"fail":"produto nao encontrado"})
    );
    assert_eq!(
        persistent_rpc(&mut gate, "/produtos/listar", b"[]"),
        restart_updated_a()
    );
    restart_assert_scope_b(&project);
    assert!(gate.try_stop());
    reaped(&gate, 5);
}

#[test]
#[ignore = "restart sequence stage 3, disposable PostgreSQL only"]
fn restart_verify_update_delete_and_restore_fixture() {
    let project = project();
    let mut gate = bridge(
        &project,
        worker(),
        FixtureConfig::from_fixture_env().unwrap(),
        FixtureScope::A,
    );
    assert_eq!(
        persistent_rpc(&mut gate, "/produtos/listar", b"[]"),
        restart_updated_a()
    );
    assert_eq!(
        persistent_rpc(&mut gate, "/produtos/excluir", b"[7001]"),
        serde_json::json!({"ok":restart_initial_a()})
    );
    assert_eq!(
        persistent_rpc(&mut gate, "/produtos/listar", b"[]"),
        restart_initial_a()
    );
    restart_assert_scope_b(&project);
    assert!(gate.try_stop());
    reaped(&gate, 3);
}
