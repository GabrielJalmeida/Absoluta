//! Explicit live classification boundary. The Core still performs no I/O.
//! This type can only be installed through the separate experimental host route.

use super::{
    AiProvider, ClassificationSession, Failure, FailureKind, Limits, ProviderFailure, Request,
    Session, SessionAuthority, Usage, private,
};
use crate::ai::ClassifyOptions;
use crate::ai::profile::{CustomEndpoint, Profile};
use crate::ai::protocol::{PreparedRequest, ProviderReply, prepare, prepare_custom};
use crate::table::Table;

/// Implemented by trusted Rust host adapters, not by .abs programs.
/// Transport must restrict destinations, time, bytes and credentials independently.
pub trait LiveTransport {
    fn exchange(&mut self, request: &PreparedRequest) -> Result<ProviderReply, ProviderFailure>;
}

struct ProtocolProvider {
    profile: Profile,
    custom: Option<CustomEndpoint>,
    model: String,
    version: Option<String>,
    transport: Box<dyn LiveTransport>,
}

impl private::Sealed for ProtocolProvider {}

impl ProtocolProvider {
    fn prepared(&self, request: Request<'_>) -> Result<PreparedRequest, ProviderFailure> {
        let prepared = match self.custom.as_ref() {
            Some(endpoint) => prepare_custom(endpoint, &self.model, request),
            None => prepare(self.profile, &self.model, request),
        }
        .map_err(|_| ProviderFailure::Denied)?;
        // Conservative initial local envelope ceiling, with headroom for
        // template and generation in the 2048-context configuration.
        // Model-specific context qualification remains a host obligation.
        if self.profile == Profile::Local && prepared.body().len() > 1536 {
            return Err(ProviderFailure::Denied);
        }
        Ok(prepared)
    }
}

impl AiProvider for ProtocolProvider {
    fn preflight(&self, request: Request<'_>) -> Result<(), ProviderFailure> {
        self.prepared(request).map(|_| ())
    }

    fn invoke(&mut self, request: Request<'_>) -> Result<Vec<u8>, ProviderFailure> {
        let prepared = self.prepared(request)?;
        let reply = self.transport.exchange(&prepared)?;
        match &self.version {
            Some(version) if version != reply.model_version() => {
                return Err(ProviderFailure::Unavailable);
            }
            None => self.version = Some(reply.model_version().to_owned()),
            _ => {}
        }
        Ok(reply.content().to_vec())
    }
}

/// A live session is structurally distinct from fixture/replay sessions.
/// The host must pass exact explicit authorization; selection alone is not a grant.
pub struct LiveSession {
    session: Session<ProtocolProvider>,
}

impl LiveSession {
    pub fn new(
        selected: Profile,
        explicitly_authorized: Profile,
        model: &str,
        transport: Box<dyn LiveTransport>,
        limits: Limits,
    ) -> Result<Self, Failure> {
        if selected == Profile::Custom
            || selected != explicitly_authorized
            || !selected.valid_model(model)
        {
            return Err(Failure::global(FailureKind::Denied));
        }
        if !limits.within_ceiling() {
            return Err(Failure::global(FailureKind::InvalidLimits));
        }
        Ok(Self {
            session: Session {
                provider: ProtocolProvider {
                    profile: selected,
                    custom: None,
                    model: if selected == Profile::Local && !model.contains(':') {
                        format!("{model}:latest")
                    } else {
                        model.to_owned()
                    },
                    version: None,
                    transport,
                },
                authorization: SessionAuthority::Live,
                limits,
                usage: Usage::default(),
            },
        })
    }

    pub fn new_custom(
        explicitly_authorized: Profile,
        endpoint: CustomEndpoint,
        model: &str,
        transport: Box<dyn LiveTransport>,
        limits: Limits,
    ) -> Result<Self, Failure> {
        if explicitly_authorized != Profile::Custom || !Profile::Custom.valid_model(model) {
            return Err(Failure::global(FailureKind::Denied));
        }
        if !limits.within_ceiling() {
            return Err(Failure::global(FailureKind::InvalidLimits));
        }
        Ok(Self {
            session: Session {
                provider: ProtocolProvider {
                    profile: Profile::Custom,
                    custom: Some(endpoint),
                    model: model.to_owned(),
                    version: None,
                    transport,
                },
                authorization: SessionAuthority::Live,
                limits,
                usage: Usage::default(),
            },
        })
    }

    pub fn usage(&self) -> Usage {
        self.session.usage()
    }

    pub fn observed_version(&self) -> Option<&str> {
        self.session.provider().version.as_deref()
    }

    pub fn classify(&mut self, input: &Table, options: &ClassifyOptions) -> Result<Table, Failure> {
        self.session.classify(input, options)
    }
}

impl ClassificationSession for LiveSession {
    fn classify(&mut self, input: &Table, options: &ClassifyOptions) -> Result<Table, Failure> {
        LiveSession::classify(self, input, options)
    }
}
