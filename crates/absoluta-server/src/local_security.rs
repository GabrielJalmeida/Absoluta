//! F6f.1: opt-in host-only identity and access decision probe.
//!
//! The trusted Rust host asserts one of three synthetic identities. This is
//! not authentication of a network client and no wire input is parsed here.
//! Coarse operations are probe labels chosen by the host, not route bindings,
//! capabilities, resource authorization or a stable product policy.

pub mod scoped;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixtureIdentity {
    A,
    B,
    C,
}

impl FixtureIdentity {
    const fn index(self) -> usize {
        match self {
            Self::A => 0,
            Self::B => 1,
            Self::C => 2,
        }
    }
}

/// An assertion by the trusted local host, never a credential from a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixturePrincipal {
    identity: FixtureIdentity,
}

impl FixturePrincipal {
    pub const fn from_host(identity: FixtureIdentity) -> Self {
        Self { identity }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixtureOperation {
    Read,
    Mutation,
}

impl FixtureOperation {
    const fn index(self) -> usize {
        match self {
            Self::Read => 0,
            Self::Mutation => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Deny,
}

/// A policy rule supplied only by the trusted host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rule {
    pub identity: FixtureIdentity,
    pub operation: FixtureOperation,
    pub decision: Decision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolicyError {
    TooManyRules,
    DuplicateRule,
}

/// Redacted denial, with no identity, policy details or operation data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccessDenied;

/// Immutable, bounded rule table. No wildcard or implicit allow. This table
/// is only an isolated probe: it does not authorize a specific route/object.
pub struct FixturePolicy {
    rules: [[Option<Decision>; 2]; 3],
}

impl FixturePolicy {
    pub fn from_rules(rules: &[Rule]) -> Result<Self, PolicyError> {
        let mut table = [[None; 2]; 3];
        if rules.len() > 6 {
            return Err(PolicyError::TooManyRules);
        }
        for rule in rules {
            let slot = &mut table[rule.identity.index()][rule.operation.index()];
            if slot.is_some() {
                return Err(PolicyError::DuplicateRule);
            }
            *slot = Some(rule.decision);
        }
        Ok(Self { rules: table })
    }

    pub fn decide(
        &self,
        principal: Option<&FixturePrincipal>,
        operation: FixtureOperation,
    ) -> Decision {
        principal
            .and_then(|principal| self.rules[principal.identity.index()][operation.index()])
            .unwrap_or(Decision::Deny)
    }

    /// The local host must supply the correct operation label. A denied
    /// decision never invokes the callback. The probe deliberately does
    /// not bind the callback to a checked route or resource; that is a
    /// separate review before integration.
    pub fn run_if_allowed<T>(
        &self,
        principal: Option<&FixturePrincipal>,
        operation: FixtureOperation,
        execute: impl FnOnce() -> T,
    ) -> Result<T, AccessDenied> {
        match self.decide(principal, operation) {
            Decision::Allow => Ok(execute()),
            Decision::Deny => Err(AccessDenied),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A_READ: Rule = Rule {
        identity: FixtureIdentity::A,
        operation: FixtureOperation::Read,
        decision: Decision::Allow,
    };
    const B_WRITE: Rule = Rule {
        identity: FixtureIdentity::B,
        operation: FixtureOperation::Mutation,
        decision: Decision::Allow,
    };
    const C_READ_DENIED: Rule = Rule {
        identity: FixtureIdentity::C,
        operation: FixtureOperation::Read,
        decision: Decision::Deny,
    };
    const IDENTITIES: [FixtureIdentity; 3] =
        [FixtureIdentity::A, FixtureIdentity::B, FixtureIdentity::C];
    const OPERATIONS: [FixtureOperation; 2] = [FixtureOperation::Read, FixtureOperation::Mutation];

    #[test]
    fn no_identity_or_rule_is_denied_by_default() {
        let policy = FixturePolicy::from_rules(&[]).unwrap();
        for operation in OPERATIONS {
            assert_eq!(policy.decide(None, operation), Decision::Deny);
            for identity in IDENTITIES {
                let principal = FixturePrincipal::from_host(identity);
                assert_eq!(policy.decide(Some(&principal), operation), Decision::Deny);
            }
        }
    }

    #[test]
    fn explicit_rules_apply_only_to_the_exact_identity_and_operation() {
        let policy = FixturePolicy::from_rules(&[A_READ, B_WRITE, C_READ_DENIED]).unwrap();
        for operation in OPERATIONS {
            assert_eq!(policy.decide(None, operation), Decision::Deny);
            for identity in IDENTITIES {
                let principal = FixturePrincipal::from_host(identity);
                let expected = match (identity, operation) {
                    (FixtureIdentity::A, FixtureOperation::Read)
                    | (FixtureIdentity::B, FixtureOperation::Mutation) => Decision::Allow,
                    _ => Decision::Deny,
                };
                assert_eq!(policy.decide(Some(&principal), operation), expected);
            }
        }
    }

    #[test]
    fn duplicate_or_conflicting_rules_are_rejected_in_both_orders() {
        let deny_a = Rule {
            decision: Decision::Deny,
            ..A_READ
        };
        for rules in [[A_READ, A_READ], [A_READ, deny_a], [deny_a, A_READ]] {
            assert!(matches!(
                FixturePolicy::from_rules(&rules),
                Err(PolicyError::DuplicateRule)
            ));
        }
        assert!(matches!(
            FixturePolicy::from_rules(&[A_READ; 7]),
            Err(PolicyError::TooManyRules)
        ));
    }

    #[test]
    fn complete_table_can_be_configured_without_an_implicit_wildcard() {
        let mut rules = Vec::new();
        for identity in IDENTITIES {
            for operation in OPERATIONS {
                rules.push(Rule {
                    identity,
                    operation,
                    decision: Decision::Allow,
                });
            }
        }
        let policy = FixturePolicy::from_rules(&rules).unwrap();
        for operation in OPERATIONS {
            assert_eq!(policy.decide(None, operation), Decision::Deny);
            for identity in IDENTITIES {
                let principal = FixturePrincipal::from_host(identity);
                assert_eq!(policy.decide(Some(&principal), operation), Decision::Allow);
            }
        }
    }

    #[test]
    fn denied_callback_has_no_effect_and_allowed_callback_runs_once() {
        let policy = FixturePolicy::from_rules(&[A_READ, C_READ_DENIED]).unwrap();
        let a = FixturePrincipal::from_host(FixtureIdentity::A);
        let c = FixturePrincipal::from_host(FixtureIdentity::C);
        let mut calls = 0;
        for (principal, operation) in [
            (None, FixtureOperation::Read),
            (Some(&a), FixtureOperation::Mutation),
            (Some(&c), FixtureOperation::Read),
        ] {
            assert_eq!(
                policy.run_if_allowed(principal, operation, || calls += 1),
                Err(AccessDenied)
            );
            assert_eq!(calls, 0);
        }
        assert_eq!(
            policy.run_if_allowed(Some(&a), FixtureOperation::Read, || {
                calls += 1;
                42
            }),
            Ok(42)
        );
        assert_eq!(calls, 1);
    }
}
