#![cfg(feature = "experimental-files")]

use absoluta_core::ai::profile::Profile;
use absoluta_core::ai::protocol::{PreparedRequest, ProviderReply};
use absoluta_core::ai::runtime::{Limits, LiveSession, LiveTransport, ProviderFailure};
use absoluta_core::file_port::{
    ExperimentalFilePort, FilePortConfig, FilePortError, run_program_with_file_port,
    run_program_with_live_ai,
};
use absoluta_core::file_scope::{FileGrants, FileOperation, RelativePath};
use absoluta_core::{
    CapabilitySet, CheckedProgram, DiagnosticCode, FileId, ResolvedProgram, RuntimeHost,
    RuntimeLimits, SourceFile, check_program_for_ai_execution, check_program_for_ai_simulation,
    lower_program, parse_program, resolve_program,
};
use std::cell::Cell;
use std::rc::Rc;

const SCRIPT: &str = "read chamados from: \"entrada/chamados.csv\" columns:\n    text id\n    text texto\nclassificados = ai.classify chamados column: \"texto\" into: [\"A\", \"B\"] as: \"categoria\" fallback: \"B\"\nsave classificados to: \"saida/classificados.csv\"\n";

fn resolved() -> ResolvedProgram {
    let source = SourceFile::from_bytes(
        FileId::new(1),
        "live.abs".into(),
        SCRIPT.as_bytes().to_vec(),
    )
    .unwrap();
    resolve_program(lower_program(parse_program(&source).unwrap())).unwrap()
}

#[derive(Default)]
struct Port {
    reads: usize,
    saved: String,
    long: bool,
}
impl ExperimentalFilePort for Port {
    fn read_text(&mut self, _: &RelativePath, _: usize) -> Result<String, FilePortError> {
        self.reads += 1;
        if self.long {
            Ok(format!(
                "id,texto\nsecret-1,first\nsecret-2,{}\n",
                "x".repeat(1800)
            ))
        } else {
            Ok("id,texto\nsecret-1,first\nsecret-2,second\n".into())
        }
    }

    fn write_new(&mut self, _: &RelativePath, text: &str) -> Result<(), FilePortError> {
        self.saved = text.into();
        Ok(())
    }
}

struct Host;
impl RuntimeHost for Host {
    fn emit_output(&mut self, _: &str) -> Result<(), String> {
        panic!("unexpected console output")
    }
}

struct Fake {
    calls: Rc<Cell<usize>>,
    change_version: bool,
}

impl LiveTransport for Fake {
    fn exchange(&mut self, request: &PreparedRequest) -> Result<ProviderReply, ProviderFailure> {
        let count = self.calls.get() + 1;
        self.calls.set(count);
        assert!(
            !std::str::from_utf8(request.body())
                .unwrap()
                .contains("secret-")
        );
        let envelope = if request.origin() == Profile::Local.origin() {
            serde_json::json!({
                "model": Profile::Local.default_model(), "done": true, "done_reason": "stop",
                "message": {"role": "assistant", "content": "{\"category\":\"A\"}"}
            })
        } else {
            let version = if self.change_version && count == 2 {
                "gemini-3.1-flash-lite-002"
            } else {
                Profile::Gemini.default_model()
            };
            serde_json::json!({
                "modelVersion": version,
                "candidates": [{"finishReason":"STOP", "content": {"role":"model",
                    "parts":[{"text":"{\"category\":\"A\"}"}]}}],
                "usageMetadata": {"promptTokenCount": 20, "totalTokenCount": 28}
            })
        };
        request
            .decode_response(&serde_json::to_vec(&envelope).unwrap())
            .map_err(|_| ProviderFailure::Unavailable)
    }
}

fn grants(write: bool) -> FileGrants {
    let mut grants = FileGrants::default();
    grants
        .grant_directory(FileOperation::Read, RelativePath::parse("entrada").unwrap())
        .unwrap();
    if write {
        grants
            .grant_directory(
                FileOperation::WriteNew,
                RelativePath::parse("saida").unwrap(),
            )
            .unwrap();
    }
    grants
}

fn session(profile: Profile, change_version: bool) -> (LiveSession, Rc<Cell<usize>>) {
    let calls = Rc::new(Cell::new(0));
    let session = LiveSession::new(
        profile,
        profile,
        profile.default_model(),
        Box::new(Fake {
            calls: calls.clone(),
            change_version,
        }),
        Limits::default(),
    )
    .unwrap_or_else(|_| panic!("session denied"));
    (session, calls)
}

fn run(
    program: &CheckedProgram,
    port: &mut Port,
    ai: &mut LiveSession,
    write: bool,
) -> absoluta_core::file_port::FilePortReport {
    run_program_with_live_ai(
        program,
        &mut Host,
        RuntimeLimits::default(),
        CapabilitySet::console(),
        FilePortConfig {
            port,
            grants: &grants(write),
            ceiling: None,
        },
        ai,
    )
}

#[test]
fn live_check_and_authority_are_distinct_from_simulation_and_ordinary_files() {
    let (mut ai, calls) = session(Profile::Local, false);
    let mut port = Port::default();
    let simulated = check_program_for_ai_simulation(resolved()).unwrap();
    assert_eq!(
        run(&simulated, &mut port, &mut ai, true)
            .result
            .unwrap_err()
            .code,
        DiagnosticCode::UnsupportedFeature
    );
    let live = check_program_for_ai_execution(resolved()).unwrap();
    let ordinary = run_program_with_file_port(
        &live,
        &mut Host,
        RuntimeLimits::default(),
        CapabilitySet::console(),
        FilePortConfig {
            port: &mut port,
            grants: &grants(true),
            ceiling: None,
        },
    );
    assert!(ordinary.result.is_err());
    assert_eq!(calls.get(), 0);
    assert_eq!(port.reads, 0);

    let denied = run(&live, &mut port, &mut ai, false);
    assert_eq!(
        denied.result.unwrap_err().code,
        DiagnosticCode::CapabilityDenied
    );
    assert_eq!(calls.get(), 0);
    assert_eq!(port.reads, 0);
}

#[test]
fn authorized_explicit_live_session_classifies_and_writes_with_typed_fake() {
    let (mut ai, calls) = session(Profile::Local, false);
    let mut port = Port::default();
    run(
        &check_program_for_ai_execution(resolved()).unwrap(),
        &mut port,
        &mut ai,
        true,
    )
    .result
    .unwrap();
    assert_eq!(calls.get(), 2);
    assert_eq!(ai.usage().calls, 2);
    assert_eq!(ai.observed_version(), Some(Profile::Local.default_model()));
    assert!(port.saved.contains("secret-1,first,A,valid,none"));
    assert!(port.saved.contains("secret-2,second,A,valid,none"));
}

#[test]
fn provider_specific_preflight_and_version_change_do_not_publish_output() {
    let live = check_program_for_ai_execution(resolved()).unwrap();
    let (mut local, calls) = session(Profile::Local, false);
    let mut port = Port {
        long: true,
        ..Port::default()
    };
    assert!(run(&live, &mut port, &mut local, true).result.is_err());
    assert_eq!(calls.get(), 0);
    assert!(port.saved.is_empty());

    let (mut remote, calls) = session(Profile::Gemini, true);
    let mut port = Port::default();
    assert!(run(&live, &mut port, &mut remote, true).result.is_err());
    assert_eq!(calls.get(), 2);
    assert!(port.saved.is_empty());
}
