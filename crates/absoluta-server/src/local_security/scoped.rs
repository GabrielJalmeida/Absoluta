//! F6f.2–4: opt-in trusted-host catalog authorization and scope binding.
//!
//! This boundary owns the actual checked gateways; callers cannot select a
//! route label, a resource partition, a storage owner or effect grants.
//! The principal is still a synthetic assertion from trusted Rust code,
//! NOT authentication of a network client. No listener uses this module.

use std::time::Instant;

use absoluta_core::backend_codec::CodecLimits;
use absoluta_core::backend_control::CancellationToken;
use absoluta_core::backend_project::ModuleProject;

use super::{AccessDenied, Decision, FixtureIdentity, FixturePrincipal};
use crate::domain::{DomainGateway, DomainManifestRoute, DomainOperation};
use crate::{BootError, DispatchError, MAX_ROUTES, Method, Reply, Request, valid_path};

/// A complete catalog is the protected resource in this probe. The checked
/// functions read or replace whole snapshots; there is no per-product ACL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogScope {
    A,
    B,
}

impl CatalogScope {
    const fn index(self) -> usize {
        match self {
            Self::A => 0,
            Self::B => 1,
        }
    }
}

/// Immutable host-supplied membership. An identity has at most one scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScopeBinding {
    pub identity: FixtureIdentity,
    pub scope: CatalogScope,
}

/// A rule for an exact checked manifest route and catalog. It cannot grant
/// a different resource than the identity's host-owned membership.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RouteGrant<'a> {
    pub identity: FixtureIdentity,
    pub scope: CatalogScope,
    pub path: &'a str,
    pub decision: Decision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopedPolicyError {
    UnsupportedManifest,
    TooManyBindings,
    DuplicateBinding,
    TooManyRules,
    WrongScope,
    UnknownRoute,
    DuplicateRule,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopedBootError {
    Policy(ScopedPolicyError),
    Gateway(BootError),
    #[cfg(feature = "local-postgres-probe")]
    WorkerConfig,
}

/// All denied operations have the same redacted outcome. Backend errors
/// remain separate, especially the persistent owner's uncertain commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopedDispatchError {
    Denied(AccessDenied),
    Domain(DispatchError),
    #[cfg(feature = "local-postgres-probe")]
    Persistent(crate::postgres_probe::PersistentDispatchError),
}

struct AccessPlan<'a> {
    routes: [Option<&'a str>; MAX_ROUTES],
    scopes: [Option<CatalogScope>; 3],
    grants: [[Option<Decision>; MAX_ROUTES]; 3],
}

impl<'a> AccessPlan<'a> {
    fn new(
        manifest: &[DomainManifestRoute<'a>],
        bindings: &[ScopeBinding],
        rules: &[RouteGrant<'_>],
    ) -> Result<Self, ScopedPolicyError> {
        if manifest.is_empty() || manifest.len() > MAX_ROUTES {
            return Err(ScopedPolicyError::UnsupportedManifest);
        }
        let mut routes = [None; MAX_ROUTES];
        for (index, route) in manifest.iter().enumerate() {
            if route.operation == DomainOperation::Stateless
                || !valid_path(route.path)
                || route.path == crate::HEALTH_PATH
                || routes[..index].contains(&Some(route.path))
            {
                return Err(ScopedPolicyError::UnsupportedManifest);
            }
            routes[index] = Some(route.path);
        }
        if bindings.len() > 3 {
            return Err(ScopedPolicyError::TooManyBindings);
        }
        let mut scopes = [None; 3];
        for binding in bindings {
            let slot = &mut scopes[binding.identity.index()];
            if slot.is_some() {
                return Err(ScopedPolicyError::DuplicateBinding);
            }
            *slot = Some(binding.scope);
        }
        if rules.len() > 3 * MAX_ROUTES {
            return Err(ScopedPolicyError::TooManyRules);
        }
        let mut grants = [[None; MAX_ROUTES]; 3];
        for rule in rules {
            let identity = rule.identity.index();
            if scopes[identity] != Some(rule.scope) {
                return Err(ScopedPolicyError::WrongScope);
            }
            let route = routes
                .iter()
                .position(|path| *path == Some(rule.path))
                .ok_or(ScopedPolicyError::UnknownRoute)?;
            let slot = &mut grants[identity][route];
            if slot.is_some() {
                return Err(ScopedPolicyError::DuplicateRule);
            }
            *slot = Some(rule.decision);
        }
        Ok(Self {
            routes,
            scopes,
            grants,
        })
    }

    fn authorize(
        &self,
        principal: Option<&FixturePrincipal>,
        request: &Request<'_>,
    ) -> Result<CatalogScope, ScopedDispatchError> {
        let denied = ScopedDispatchError::Denied(AccessDenied);
        let identity = principal.ok_or(denied)?.identity.index();
        let scope = self.scopes[identity].ok_or(denied)?;
        if request.method != Method::Post || !valid_path(request.path) {
            return Err(denied);
        }
        let route = self
            .routes
            .iter()
            .position(|path| *path == Some(request.path))
            .ok_or(denied)?;
        match self.grants[identity][route] {
            Some(Decision::Allow) => Ok(scope),
            _ => Err(denied),
        }
    }
}

/// Owns two independent snapshots booted from the same checked manifest.
/// Membership, route decision and owner selection happen before decoding
/// client bytes. No mutable gateway or arbitrary execution callback escapes.
pub struct ScopedMemoryGateway<'a> {
    plan: AccessPlan<'a>,
    gateways: [DomainGateway<'a>; 2],
}

impl<'a> ScopedMemoryGateway<'a> {
    pub fn boot(
        project: &'a ModuleProject,
        manifest: &[DomainManifestRoute<'a>],
        codec: CodecLimits,
        bindings: &[ScopeBinding],
        rules: &[RouteGrant<'_>],
    ) -> Result<Self, ScopedBootError> {
        let plan = AccessPlan::new(manifest, bindings, rules).map_err(ScopedBootError::Policy)?;
        let a = DomainGateway::boot_manifest(project, manifest, codec)
            .map_err(ScopedBootError::Gateway)?;
        let b = DomainGateway::boot_manifest(project, manifest, codec)
            .map_err(ScopedBootError::Gateway)?;
        Ok(Self {
            plan,
            gateways: [a, b],
        })
    }

    pub fn dispatch(
        &mut self,
        principal: Option<&FixturePrincipal>,
        request: Request<'_>,
        token: &CancellationToken,
        deadline: Instant,
    ) -> Result<Reply, ScopedDispatchError> {
        let scope = self.plan.authorize(principal, &request)?;
        self.gateways[scope.index()]
            .dispatch(request, token, deadline)
            .map_err(ScopedDispatchError::Domain)
    }

    pub fn stop(&mut self) {
        for gateway in &mut self.gateways {
            gateway.stop();
        }
    }
}

#[cfg(feature = "local-postgres-probe")]
mod persistent {
    use std::path::PathBuf;

    use absoluta_core::RuntimeLimits;
    use absoluta_postgres_port::{ConnectionPort, FixtureConfig, FixtureScope, PortCounters};

    use super::*;
    use crate::postgres_probe::PostgresProbeGateway;

    /// Each owner is created here from the exact checked manifest; the
    /// two existing PostgreSQL fixture scopes are fixed by construction.
    /// No caller supplies a gateway/worker/scope on an invocation, and an
    /// uncertain commit stays latched on its original owner.
    pub struct ScopedPersistentGateway<'a> {
        plan: AccessPlan<'a>,
        gateways: [PostgresProbeGateway<'a>; 2],
    }

    impl<'a> ScopedPersistentGateway<'a> {
        pub fn boot(
            project: &'a ModuleProject,
            manifest: &[DomainManifestRoute<'a>],
            codec: CodecLimits,
            bindings: &[ScopeBinding],
            rules: &[RouteGrant<'_>],
            worker: PathBuf,
            configs: [FixtureConfig; 2],
        ) -> Result<Self, ScopedBootError> {
            let plan = AccessPlan::new(manifest, bindings, rules).map_err(ScopedBootError::Policy)?;
            let a = DomainGateway::boot_manifest(project, manifest, codec)
                .map_err(ScopedBootError::Gateway)?;
            let b = DomainGateway::boot_manifest(project, manifest, codec)
                .map_err(ScopedBootError::Gateway)?;
            let a_port = ConnectionPort::new(worker.clone())
                .map_err(|_| ScopedBootError::WorkerConfig)?;
            let b_port =
                ConnectionPort::new(worker).map_err(|_| ScopedBootError::WorkerConfig)?;
            let [a_config, b_config] = configs;
            Ok(Self {
                plan,
                gateways: [
                    PostgresProbeGateway::new(a, a_port, a_config, FixtureScope::A),
                    PostgresProbeGateway::new(b, b_port, b_config, FixtureScope::B),
                ],
            })
        }

        pub fn dispatch(
            &mut self,
            principal: Option<&FixturePrincipal>,
            request: Request<'_>,
            token: &CancellationToken,
            deadline: Instant,
        ) -> Result<Reply, ScopedDispatchError> {
            let scope = self.plan.authorize(principal, &request)?;
            self.gateways[scope.index()]
                .dispatch_persistent(request, RuntimeLimits::default(), token, deadline)
                .map_err(ScopedDispatchError::Persistent)
        }

        /// Trusted operator diagnostic, not a client operation or route.
        pub fn scope_counters(&self, scope: CatalogScope) -> PortCounters {
            self.gateways[scope.index()].counters()
        }

        /// Attempt clean shutdown of both independent owners, even if the
        /// first is quarantined. Never retry a business request.
        pub fn try_stop(&mut self) -> bool {
            let [a, b] = &mut self.gateways;
            let a_stopped = a.try_stop();
            let b_stopped = b.try_stop();
            a_stopped && b_stopped
        }
    }
}

#[cfg(feature = "local-postgres-probe")]
pub use persistent::ScopedPersistentGateway;
