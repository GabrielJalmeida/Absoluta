//! Versioned, canonical internal receipt for a bounded disposable fixture.
//! Not a public idempotency API; no caller-supplied serialized values.
use crate::{
    FixtureScope,
    reservation::ReservationSnapshot,
    reservation_wire,
    snapshot_wire::{WireError, require_eof},
};
use std::io::Cursor;

pub const MAX_RECEIPTS: i64 = 64;
pub const MAX_RECEIPT_BYTES: usize = 828;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReservationCommand {
    Reserve { id: i64, quantity: i64 },
    Cancel { id: i64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReservationRejection {
    InvalidCommand,
    Duplicate,
    Capacity,
    InsufficientStock,
    AlreadyCancelled,
    NotFound,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReservationEvaluation {
    Candidate(ReservationSnapshot),
    Rejected(ReservationRejection),
}

pub fn command_matches(
    old: &ReservationSnapshot,
    next: &ReservationSnapshot,
    command: ReservationCommand,
) -> bool {
    if old.scope != next.scope || old.product_id != next.product_id || old.total != next.total {
        return false;
    }
    match command {
        ReservationCommand::Reserve { id, quantity } => {
            next.holds.len() == old.holds.len() + 1
                && next.holds.starts_with(&old.holds)
                && next
                    .holds
                    .last()
                    .is_some_and(|h| h.id == id && h.quantity == quantity && h.active)
        }
        ReservationCommand::Cancel { id } => {
            let mut changed = false;
            if old.holds.len() != next.holds.len() {
                return false;
            }
            for (before, after) in old.holds.iter().zip(&next.holds) {
                if before == after {
                    continue;
                }
                if changed
                    || before.id != id
                    || after.id != id
                    || before.ordinal != after.ordinal
                    || before.quantity != after.quantity
                    || !before.active
                    || after.active
                {
                    return false;
                }
                changed = true;
            }
            changed
        }
    }
}

/// Injective fixed-width identity for two closed commands. Not a hash or
/// user-provided string. Scope and positive request key are separate fields.
impl ReservationCommand {
    pub fn fingerprint(self) -> [u8; 17] {
        let (tag, id, quantity) = match self {
            Self::Reserve { id, quantity } => (1, id, quantity),
            Self::Cancel { id } => (2, id, 0),
        };
        let mut bytes = [0; 17];
        bytes[0] = tag;
        bytes[1..9].copy_from_slice(&id.to_be_bytes());
        bytes[9..17].copy_from_slice(&quantity.to_be_bytes());
        bytes
    }

    pub fn from_fingerprint(bytes: &[u8]) -> Result<Self, WireError> {
        let [tag, id @ ..] = bytes else {
            return Err(WireError::InvalidFrame);
        };
        if id.len() != 16 {
            return Err(WireError::InvalidFrame);
        }
        let id_value = i64::from_be_bytes(id[..8].try_into().map_err(|_| WireError::InvalidFrame)?);
        let quantity = i64::from_be_bytes(id[8..].try_into().map_err(|_| WireError::InvalidFrame)?);
        match tag {
            1 => Ok(Self::Reserve {
                id: id_value,
                quantity,
            }),
            2 if quantity == 0 => Ok(Self::Cancel { id: id_value }),
            _ => Err(WireError::InvalidFrame),
        }
    }
}

impl ReservationEvaluation {
    /// Persist the exact pre-publication result, including domain rejection.
    pub fn encode_receipt(&self, scope: FixtureScope) -> Result<Vec<u8>, WireError> {
        let mut bytes = Vec::new();
        match self {
            Self::Candidate(snapshot) => {
                bytes.push(1);
                reservation_wire::write_initial(&mut bytes, scope, snapshot)?;
            }
            Self::Rejected(reason) => {
                bytes.extend([
                    2,
                    match reason {
                        ReservationRejection::InvalidCommand => 1,
                        ReservationRejection::Duplicate => 2,
                        ReservationRejection::Capacity => 3,
                        ReservationRejection::InsufficientStock => 4,
                        ReservationRejection::AlreadyCancelled => 5,
                        ReservationRejection::NotFound => 6,
                    },
                ]);
            }
        }
        if bytes.len() > MAX_RECEIPT_BYTES {
            return Err(WireError::InvalidFrame);
        }
        Ok(bytes)
    }

    pub fn decode_receipt(scope: FixtureScope, bytes: &[u8]) -> Result<Self, WireError> {
        if bytes.len() > MAX_RECEIPT_BYTES {
            return Err(WireError::InvalidFrame);
        }
        match bytes {
            [1, body @ ..] => {
                let mut input = Cursor::new(body);
                let snapshot = reservation_wire::read_initial(&mut input, scope)?;
                require_eof(&mut input)?;
                Ok(Self::Candidate(snapshot))
            }
            [2, code] => Ok(Self::Rejected(match code {
                1 => ReservationRejection::InvalidCommand,
                2 => ReservationRejection::Duplicate,
                3 => ReservationRejection::Capacity,
                4 => ReservationRejection::InsufficientStock,
                5 => ReservationRejection::AlreadyCancelled,
                6 => ReservationRejection::NotFound,
                _ => return Err(WireError::InvalidFrame),
            })),
            _ => Err(WireError::InvalidFrame),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reservation::{Hold, MAX_HOLDS};

    #[test]
    fn command_fingerprint_canonical_distinguishes_kind_and_arguments() {
        let commands = [
            ReservationCommand::Reserve { id: 1, quantity: 0 },
            ReservationCommand::Cancel { id: 1 },
            ReservationCommand::Reserve {
                id: i64::MIN,
                quantity: i64::MAX,
            },
            ReservationCommand::Reserve { id: 1, quantity: 1 },
        ];
        for (i, c) in commands.iter().enumerate() {
            let bytes = c.fingerprint();
            assert_eq!(ReservationCommand::from_fingerprint(&bytes), Ok(*c));
            for other in &commands[..i] {
                assert_ne!(bytes, other.fingerprint());
            }
            assert!(ReservationCommand::from_fingerprint(&bytes[..16]).is_err());
        }
        let mut invalid = commands[1].fingerprint();
        invalid[16] = 1;
        assert!(ReservationCommand::from_fingerprint(&invalid).is_err());
    }

    #[test]
    fn receipt_is_exact_bounded_and_scope_checked() {
        let scope = FixtureScope::A;
        let snapshot = ReservationSnapshot {
            scope,
            product_id: 1,
            total: i64::MAX,
            holds: (0..MAX_HOLDS)
                .map(|i| Hold {
                    id: i as i64 + 1,
                    ordinal: i as i64,
                    quantity: 1,
                    active: true,
                })
                .collect(),
        };
        let expected = ReservationEvaluation::Candidate(snapshot);
        let bytes = expected.encode_receipt(scope).unwrap();
        assert_eq!(bytes.len(), MAX_RECEIPT_BYTES);
        assert_eq!(
            ReservationEvaluation::decode_receipt(scope, &bytes),
            Ok(expected)
        );
        assert!(ReservationEvaluation::decode_receipt(FixtureScope::B, &bytes).is_err());
        for n in 0..bytes.len() {
            assert!(ReservationEvaluation::decode_receipt(scope, &bytes[..n]).is_err());
        }
        let mut trailing = bytes;
        trailing.push(0);
        assert!(ReservationEvaluation::decode_receipt(scope, &trailing).is_err());
        for reason in [
            ReservationRejection::InvalidCommand,
            ReservationRejection::Duplicate,
            ReservationRejection::Capacity,
            ReservationRejection::InsufficientStock,
            ReservationRejection::AlreadyCancelled,
            ReservationRejection::NotFound,
        ] {
            let expected = ReservationEvaluation::Rejected(reason);
            let mut bytes = expected.encode_receipt(scope).unwrap();
            assert_eq!(
                ReservationEvaluation::decode_receipt(scope, &bytes),
                Ok(expected)
            );
            bytes.push(0);
            assert!(ReservationEvaluation::decode_receipt(scope, &bytes).is_err());
        }
        assert!(ReservationEvaluation::decode_receipt(scope, &[2, 7]).is_err());
    }
}
