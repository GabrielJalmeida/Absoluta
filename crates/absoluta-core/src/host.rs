//! Trusted host boundary for the currently implemented console effects.
//! Requirements describe possible effects; only the trusted caller grants them.

use crate::ai::runtime::{ClassificationSession, ReplayProvider, Session};
use crate::checker::CheckedProgram;
use crate::diag::{Diagnostic, DiagnosticCode};
use crate::effects::{EffectTarget, analyze_effects};
use crate::input::InputError;
use crate::intent::Effect;
use crate::source::Span;

/// Console adapter supplied by trusted Rust code, not by an Absoluta script.
pub trait RuntimeHost {
    fn emit_output(&mut self, text: &str) -> Result<(), String>;

    /// Return one line without LF/CRLF, None at EOF, or a typed failure.
    /// Never materialize more than max_bytes bytes of line payload.
    /// Unavailable denotes an unsupported or unavailable input capability,
    /// without consuming input.
    /// UnknownFixture is simulation-only: no concrete value is known.
    /// Io and TooLarge may have consumed part of a response.
    fn read_input(&mut self, _max_bytes: usize) -> Result<Option<Vec<u8>>, InputError> {
        Err(InputError::Unavailable)
    }
}

/// Authority granted by a trusted caller for one execution.
/// Default is deny-all. Each grant names one fixed console target.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CapabilitySet {
    console_read: bool,
    console_write: bool,
}

impl CapabilitySet {
    pub const fn none() -> Self {
        Self {
            console_read: false,
            console_write: false,
        }
    }

    /// Explicit compatibility grant for the existing interactive CLI.
    pub const fn console() -> Self {
        Self::none()
            .with(Effect::ConsoleRead)
            .with(Effect::ConsoleWrite)
    }

    /// Add a supported console grant. File effects remain ungrantable
    /// in this static slice; requesting one never broadens authority.
    pub const fn with(mut self, effect: Effect) -> Self {
        match effect {
            Effect::ConsoleRead => self.console_read = true,
            Effect::ConsoleWrite => self.console_write = true,
            // Filesystem authority cannot be represented or granted yet.
            Effect::FileRead | Effect::FileWriteNew | Effect::AiInvoke => {}
        }
        self
    }

    pub const fn allows(self, effect: Effect) -> bool {
        match effect {
            Effect::ConsoleRead => self.console_read,
            Effect::ConsoleWrite => self.console_write,
            Effect::FileRead | Effect::FileWriteNew | Effect::AiInvoke => false,
        }
    }

    /// Effective grants are the intersection of the trusted grant and the ceiling.
    pub const fn intersection(self, ceiling: Self) -> Self {
        Self {
            console_read: self.console_read && ceiling.console_read,
            console_write: self.console_write && ceiling.console_write,
        }
    }

    fn authorize(self, request: EffectRequest) -> Result<(), Diagnostic> {
        // Scope is exact for the only two implemented targets. A future
        // adapter must validate concrete resource identity as well as kind.
        let target_matches = matches!(
            (request.effect, request.target),
            (Effect::ConsoleRead, EffectTarget::Stdin)
                | (Effect::ConsoleWrite, EffectTarget::Stdout)
        );
        if target_matches && self.allows(request.effect) {
            Ok(())
        } else {
            Err(Diagnostic::error(
                DiagnosticCode::CapabilityDenied,
                format!(
                    "missing capability '{}' for target '{}'",
                    request.effect.as_str(),
                    request.target.as_str()
                ),
                Some(request.origin),
            ))
        }
    }

    /// Recompute requirements from this checked program, never from a
    /// prior report. Reject both unconditional and potential effects.
    pub fn preflight(self, program: &CheckedProgram) -> Result<(), Diagnostic> {
        for requirement in analyze_effects(program)? {
            self.authorize(EffectRequest {
                effect: requirement.effect,
                target: requirement.target,
                origin: requirement.origin,
            })?;
        }
        Ok(())
    }
}

// Request metadata deliberately excludes user data and prompt payloads.
// The gateway below constructs this from the actual operation.
#[derive(Clone, Copy)]
struct EffectRequest {
    effect: Effect,
    target: EffectTarget,
    origin: Span,
}

enum EffectOutcome<T> {
    Confirmed(T),
    Denied(Diagnostic),
    FailedKnown(Diagnostic),
    Unknown(Diagnostic),
}

impl<T> EffectOutcome<T> {
    fn into_result(self) -> Result<T, Diagnostic> {
        match self {
            Self::Confirmed(value) => Ok(value),
            Self::Denied(error) | Self::FailedKnown(error) | Self::Unknown(error) => Err(error),
        }
    }
}

/// Private evaluator boundary. Implementations still recheck concrete scope.
pub(crate) trait FileAccess {
    fn read(&mut self, path: &str, max_bytes: usize, span: Span) -> Result<String, Diagnostic>;
    fn save(&mut self, path: &str, text: String, span: Span) -> Result<(), Diagnostic>;

    // This is called only at an authorized typed XLSX read or inspection site.
    fn read_xlsx(
        &mut self,
        path: &str,
        max_bytes: usize,
        span: Span,
    ) -> Result<Vec<u8>, Diagnostic>;
}

impl FileAccess for crate::file_sim::FileSimulation {
    fn read(&mut self, path: &str, max_bytes: usize, span: Span) -> Result<String, Diagnostic> {
        crate::file_sim::FileSimulation::read(self, path, max_bytes, span)
    }

    fn save(&mut self, path: &str, text: String, span: Span) -> Result<(), Diagnostic> {
        crate::file_sim::FileSimulation::save(self, path, text, span)
    }

    fn read_xlsx(
        &mut self,
        path: &str,
        max_bytes: usize,
        span: Span,
    ) -> Result<Vec<u8>, Diagnostic> {
        crate::file_sim::FileSimulation::read_binary_fixture(self, path, max_bytes, span)
    }
}

/// No evaluator code gets direct access to the raw adapter.
pub(crate) struct AuthorizedHost<'a, H: RuntimeHost> {
    adapter: &'a mut H,
    capabilities: CapabilitySet,
    files: Option<(&'a mut dyn FileAccess, crate::file_sim::FileTargetPlan)>,
    ai: Option<&'a mut dyn ClassificationSession>,
}

impl<'a, H: RuntimeHost> AuthorizedHost<'a, H> {
    pub(crate) fn new(adapter: &'a mut H, capabilities: CapabilitySet) -> Self {
        Self {
            adapter,
            capabilities,
            files: None,
            ai: None,
        }
    }

    pub(crate) fn with_files(
        mut self,
        files: &'a mut dyn FileAccess,
        plan: crate::file_sim::FileTargetPlan,
    ) -> Self {
        self.files = Some((files, plan));
        self
    }

    /// Replay is the only installed authority. Keep this entry point typed
    /// so that a live provider cannot be installed through simulation.
    pub(crate) fn with_ai_replay(mut self, ai: Option<&'a mut Session<ReplayProvider>>) -> Self {
        self.ai = match ai {
            Some(session) if session.is_authorized() => Some(session),
            _ => None,
        };
        self
    }

    #[cfg(feature = "experimental-files")]
    pub(crate) fn with_ai_live(
        mut self,
        ai: Option<&'a mut crate::ai::runtime::LiveSession>,
    ) -> Self {
        self.ai = ai.map(|session| session as &mut dyn ClassificationSession);
        self
    }

    pub(crate) fn ai_session(
        &mut self,
        origin: Span,
    ) -> Result<&mut (dyn ClassificationSession + 'a), Diagnostic> {
        match self.ai.as_mut() {
            Some(session) => Ok(&mut **session),
            None => Err(Diagnostic::error(
                DiagnosticCode::CapabilityDenied,
                "AI replay is not authorized",
                Some(origin),
            )),
        }
    }

    pub(crate) fn require_files(&self, origin: Span) -> Result<(), Diagnostic> {
        if self.files.is_some() {
            Ok(())
        } else {
            Err(Diagnostic::error(
                DiagnosticCode::CapabilityDenied,
                "filesystem execution is not available yet",
                Some(origin),
            ))
        }
    }

    pub(crate) fn read_file(
        &mut self,
        path: &str,
        max_bytes: usize,
        origin: Span,
    ) -> Result<String, Diagnostic> {
        self.require_files(origin)?;
        let (files, plan) = self.files.as_mut().ok_or_else(|| {
            Diagnostic::error(
                DiagnosticCode::InternalError,
                "missing file session",
                Some(origin),
            )
        })?;
        plan.authorize(crate::file_scope::FileOperation::Read, path, origin)?;
        files.read(path, max_bytes, origin)
    }

    pub(crate) fn read_xlsx(
        &mut self,
        path: &str,
        max_bytes: usize,
        origin: Span,
    ) -> Result<Vec<u8>, Diagnostic> {
        self.require_files(origin)?;
        let (files, plan) = self.files.as_mut().ok_or_else(|| {
            Diagnostic::error(
                DiagnosticCode::InternalError,
                "missing file session",
                Some(origin),
            )
        })?;
        plan.authorize_xlsx(path, origin)?;
        files.read_xlsx(path, max_bytes, origin)
    }

    pub(crate) fn save_file(
        &mut self,
        path: &str,
        text: String,
        origin: Span,
    ) -> Result<(), Diagnostic> {
        self.require_files(origin)?;
        let (files, plan) = self.files.as_mut().ok_or_else(|| {
            Diagnostic::error(
                DiagnosticCode::InternalError,
                "missing file session",
                Some(origin),
            )
        })?;
        plan.authorize(crate::file_scope::FileOperation::WriteNew, path, origin)?;
        files.save(path, text, origin)
    }

    pub(crate) fn write(&mut self, text: &str, origin: Span) -> Result<(), Diagnostic> {
        self.write_effect(text, origin).into_result()
    }

    fn write_effect(&mut self, text: &str, origin: Span) -> EffectOutcome<()> {
        let request = EffectRequest {
            effect: Effect::ConsoleWrite,
            target: EffectTarget::Stdout,
            origin,
        };
        if let Err(error) = self.capabilities.authorize(request) {
            return EffectOutcome::Denied(error);
        }
        match self.adapter.emit_output(text) {
            Ok(()) => EffectOutcome::Confirmed(()),
            // A failing write or flush may have already emitted bytes.
            // Never retry and do not expose arbitrary adapter error text.
            Err(_) => EffectOutcome::Unknown(Diagnostic::error(
                DiagnosticCode::InternalError,
                "output host unavailable or write failed; output may be partial",
                Some(origin),
            )),
        }
    }

    pub(crate) fn read(
        &mut self,
        max_bytes: usize,
        origin: Span,
    ) -> Result<Option<Vec<u8>>, Diagnostic> {
        self.read_effect(max_bytes, origin).into_result()
    }

    fn read_effect(&mut self, max_bytes: usize, origin: Span) -> EffectOutcome<Option<Vec<u8>>> {
        let request = EffectRequest {
            effect: Effect::ConsoleRead,
            target: EffectTarget::Stdin,
            origin,
        };
        if let Err(error) = self.capabilities.authorize(request) {
            return EffectOutcome::Denied(error);
        }
        match self.adapter.read_input(max_bytes) {
            Ok(value) => EffectOutcome::Confirmed(value),
            Err(InputError::UnknownFixture) => EffectOutcome::Unknown(Diagnostic::error(
                DiagnosticCode::DryRunIncomplete,
                "dry-run needs a simulated input response; no real input was read",
                Some(origin),
            )),
            Err(InputError::Unavailable) => EffectOutcome::FailedKnown(Diagnostic::error(
                DiagnosticCode::InputUnavailable,
                "input host unavailable or read failed",
                Some(origin),
            )),
            Err(InputError::Io) => EffectOutcome::Unknown(Diagnostic::error(
                DiagnosticCode::InputUnavailable,
                "input host unavailable or read failed",
                Some(origin),
            )),
            Err(InputError::TooLarge) => EffectOutcome::Unknown(Diagnostic::error(
                DiagnosticCode::RuntimeLimit,
                "runtime input size or cumulative budget exceeded",
                Some(origin),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FileId, SourceFile};

    #[derive(Default)]
    struct Spy {
        writes: usize,
        reads: usize,
        fail_output: bool,
        fail_input: Option<InputError>,
    }

    impl RuntimeHost for Spy {
        fn emit_output(&mut self, _: &str) -> Result<(), String> {
            self.writes += 1;
            if self.fail_output {
                Err("private adapter details".into())
            } else {
                Ok(())
            }
        }

        fn read_input(&mut self, _: usize) -> Result<Option<Vec<u8>>, InputError> {
            self.reads += 1;
            match self.fail_input {
                Some(error) => Err(error),
                None => Ok(Some(b"ok".to_vec())),
            }
        }
    }

    fn span() -> Span {
        let source =
            SourceFile::from_bytes(FileId::new(1), "test.abs".into(), b"x".to_vec()).unwrap();
        source.span(0, 1).unwrap()
    }

    #[test]
    fn default_is_deny_all_and_each_grant_is_independent() {
        let none = CapabilitySet::default();
        assert_eq!(none, CapabilitySet::none());
        assert!(!none.allows(Effect::ConsoleRead));
        assert!(!none.allows(Effect::ConsoleWrite));
        let read = none.with(Effect::ConsoleRead);
        assert!(read.allows(Effect::ConsoleRead));
        assert!(!read.allows(Effect::ConsoleWrite));
        let write = none.with(Effect::ConsoleWrite);
        assert!(!write.allows(Effect::ConsoleRead));
        assert!(write.allows(Effect::ConsoleWrite));
        assert_eq!(read.with(Effect::ConsoleWrite), CapabilitySet::console());
    }

    #[test]
    fn ai_host_requires_explicit_authorized_replay_even_with_console_grants() {
        use crate::ai::CLASSIFY;
        use crate::ai::runtime::{Authorization, Limits, REPLAY_VERSION};

        // Ordinary capabilities cannot grant AI, even if explicitly requested.
        let grants = CapabilitySet::console().with(Effect::AiInvoke);
        assert!(!grants.allows(Effect::AiInvoke));
        let mut adapter = Spy::default();
        let mut host = AuthorizedHost::new(&mut adapter, grants);
        assert!(matches!(
            host.ai_session(span()),
            Err(error) if error.code == DiagnosticCode::CapabilityDenied
        ));

        for authorization in [Authorization::Denied, Authorization::FixtureOnly] {
            let replay = ReplayProvider::new(REPLAY_VERSION, CLASSIFY.id, Vec::new()).unwrap();
            let mut session = Session::new(replay, authorization, Limits::default()).unwrap();
            let mut host =
                AuthorizedHost::new(&mut adapter, grants).with_ai_replay(Some(&mut session));
            assert_eq!(
                host.ai_session(span()).is_ok(),
                authorization == Authorization::FixtureOnly
            );
            assert_eq!(session.usage().calls, 0);
        }
        assert_eq!(adapter.writes, 0);
        assert_eq!(adapter.reads, 0);
    }

    #[test]
    fn intersection_never_amplifies_authority() {
        let read = CapabilitySet::none().with(Effect::ConsoleRead);
        let write = CapabilitySet::none().with(Effect::ConsoleWrite);
        for grant in [CapabilitySet::none(), read, write, CapabilitySet::console()] {
            for ceiling in [CapabilitySet::none(), read, write, CapabilitySet::console()] {
                let effective = grant.intersection(ceiling);
                for effect in [Effect::ConsoleRead, Effect::ConsoleWrite] {
                    assert_eq!(
                        effective.allows(effect),
                        grant.allows(effect) && ceiling.allows(effect)
                    );
                }
            }
        }
    }

    #[test]
    fn rejects_mismatched_concrete_target() {
        let error = CapabilitySet::console()
            .authorize(EffectRequest {
                effect: Effect::ConsoleRead,
                target: EffectTarget::Stdout,
                origin: span(),
            })
            .unwrap_err();
        assert_eq!(error.code, DiagnosticCode::CapabilityDenied);
    }

    #[test]
    fn gateway_denies_each_operation_even_without_preflight() {
        let mut spy = Spy::default();
        let mut host = AuthorizedHost::new(&mut spy, CapabilitySet::none());
        assert!(matches!(
            host.write_effect("x", span()),
            EffectOutcome::Denied(_)
        ));
        assert!(matches!(
            host.read_effect(4, span()),
            EffectOutcome::Denied(_)
        ));
        assert_eq!(spy.writes, 0);
        assert_eq!(spy.reads, 0);
    }

    #[test]
    fn gateway_rechecks_read_and_write_independently() {
        let mut spy = Spy::default();
        let mut host =
            AuthorizedHost::new(&mut spy, CapabilitySet::none().with(Effect::ConsoleRead));
        assert_eq!(host.read(4, span()).unwrap(), Some(b"ok".to_vec()));
        assert_eq!(
            host.write("x", span()).unwrap_err().code,
            DiagnosticCode::CapabilityDenied
        );
        let mut host =
            AuthorizedHost::new(&mut spy, CapabilitySet::none().with(Effect::ConsoleWrite));
        host.write("x", span()).unwrap();
        assert_eq!(
            host.read(4, span()).unwrap_err().code,
            DiagnosticCode::CapabilityDenied
        );
        assert_eq!(spy.reads, 1);
        assert_eq!(spy.writes, 1);
    }

    #[test]
    fn classifies_failed_output_as_unknown_and_redacts_adapter_error() {
        let mut spy = Spy {
            fail_output: true,
            ..Spy::default()
        };
        let mut host = AuthorizedHost::new(&mut spy, CapabilitySet::console());
        let EffectOutcome::Unknown(error) = host.write_effect("private payload", span()) else {
            panic!("expected uncertain write");
        };
        assert_eq!(error.code, DiagnosticCode::InternalError);
        assert!(!error.message.contains("private"));
        assert_eq!(spy.writes, 1);
    }

    #[test]
    fn classifies_input_failures_without_retrying() {
        for failure in [
            InputError::Unavailable,
            InputError::Io,
            InputError::TooLarge,
            InputError::UnknownFixture,
        ] {
            let mut spy = Spy {
                fail_input: Some(failure),
                ..Spy::default()
            };
            let mut host = AuthorizedHost::new(&mut spy, CapabilitySet::console());
            let outcome = host.read_effect(4, span());
            match failure {
                InputError::Unavailable => {
                    assert!(matches!(outcome, EffectOutcome::FailedKnown(_)))
                }
                InputError::Io | InputError::TooLarge | InputError::UnknownFixture => {
                    assert!(matches!(outcome, EffectOutcome::Unknown(_)))
                }
            }
            assert_eq!(spy.reads, 1);
        }
    }
}
