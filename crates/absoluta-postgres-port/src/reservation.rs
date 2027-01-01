//! Driver-free bounded DTO shared between the trusted host and disposable
//! reservation transaction. The scope and ordinal are storage metadata.
use crate::FixtureScope;

pub const MAX_HOLDS: usize = 32;
const PRODUCT: i64 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hold {
    pub id: i64,
    pub ordinal: i64,
    pub quantity: i64,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReservationSnapshot {
    pub scope: FixtureScope,
    pub product_id: i64,
    pub total: i64,
    pub holds: Vec<Hold>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidSnapshot {
    Structure,
    Capacity,
    InsufficientStock,
    Transition,
}

impl ReservationSnapshot {
    /// Subtract only positive active quantities, rejecting before underflow.
    /// Cancelled records retain identity and consume the fixture row budget.
    pub fn available(&self) -> Result<i64, InvalidSnapshot> {
        if self.product_id != PRODUCT || self.total < 0 {
            return Err(InvalidSnapshot::Structure);
        }
        if self.holds.len() > MAX_HOLDS {
            return Err(InvalidSnapshot::Capacity);
        }
        let mut remaining = self.total;
        for (i, hold) in self.holds.iter().enumerate() {
            if hold.id <= 0
                || hold.quantity <= 0
                || hold.ordinal != i as i64
                || self.holds[..i].iter().any(|old| old.id == hold.id)
            {
                return Err(InvalidSnapshot::Structure);
            }
            if hold.active {
                if hold.quantity > remaining {
                    return Err(InvalidSnapshot::InsufficientStock);
                }
                remaining -= hold.quantity;
            }
        }
        Ok(remaining)
    }
}

