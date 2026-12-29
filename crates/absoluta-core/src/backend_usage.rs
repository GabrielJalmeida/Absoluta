//! Experimental logical accounting for one invocation, not an allocator,
//! wall-clock meter, quota manager or physical RSS measurement.

use crate::RuntimeLimits;

/// Accepted reservations/charges against one cumulative logical limit.
/// A failed charge never consumes the remainder. Allocation can subsequently
/// fail after a charge was accepted; charged is not a count of physical bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CounterUsage {
    pub limit: usize,
    pub charged: usize,
    /// True only when a cumulative charge exceeded the remaining allowance.
    /// Other failures (per-value limits, depth, allocation, control) can leave
    /// this false, even when the public error is RuntimeLimit.
    pub denied_charge: bool,
}

/// A detached snapshot from the evaluator, not a shared or mutable ledger.
/// Text includes materialized input text, copies and intermediate results.
/// Console counters are NOT decoded API input or encoded response bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvocationUsage {
    pub steps: CounterUsage,
    pub text_bytes: CounterUsage,
    pub list_items: CounterUsage,
    pub console_input_bytes: CounterUsage,
    pub console_output_bytes: CounterUsage,
    pub frames_entered: usize,
    pub peak_call_depth: usize,
}

pub(crate) struct BudgetCounter {
    limit: usize,
    remaining: usize,
    denied_charge: bool,
}

impl BudgetCounter {
    fn new(limit: usize) -> Self {
        Self {
            limit,
            remaining: limit,
            denied_charge: false,
        }
    }

    pub(crate) fn remaining(&self) -> usize {
        self.remaining
    }

    pub(crate) fn try_charge(&mut self, amount: usize) -> bool {
        if let Some(remaining) = self.remaining.checked_sub(amount) {
            self.remaining = remaining;
            true
        } else {
            self.denied_charge = true;
            false
        }
    }

    fn snapshot(&self) -> CounterUsage {
        CounterUsage {
            limit: self.limit,
            charged: self.limit - self.remaining,
            denied_charge: self.denied_charge,
        }
    }
}

/// Owns the evaluator's original cumulative allowances; no copied or shared
/// execution budgets. This initial ledger keeps the existing charge order and
/// per-value limits; no new allowance or reserve/release protocol.
pub(crate) struct BudgetLedger {
    pub(crate) steps: BudgetCounter,
    pub(crate) text_bytes: BudgetCounter,
    pub(crate) list_items: BudgetCounter,
    pub(crate) console_input_bytes: BudgetCounter,
    pub(crate) console_output_bytes: BudgetCounter,
    frames_entered: usize,
    peak_call_depth: usize,
}

impl BudgetLedger {
    pub(crate) fn new(limits: RuntimeLimits, hard_input_limit: usize) -> Self {
        Self {
            steps: BudgetCounter::new(limits.max_steps),
            text_bytes: BudgetCounter::new(limits.max_total_text_bytes),
            list_items: BudgetCounter::new(limits.max_total_list_items),
            console_input_bytes: BudgetCounter::new(
                limits.max_total_input_bytes.min(hard_input_limit),
            ),
            console_output_bytes: BudgetCounter::new(limits.max_output_bytes),
            frames_entered: 0,
            peak_call_depth: 0,
        }
    }

    pub(crate) fn enter_frame(&mut self, depth: usize) {
        // Every entered frame requires a charged call step, so the step
        // budget already bounds this count. Saturate defensively.
        self.frames_entered = self.frames_entered.saturating_add(1);
        self.peak_call_depth = self.peak_call_depth.max(depth);
    }

    pub(crate) fn snapshot(&self) -> InvocationUsage {
        InvocationUsage {
            steps: self.steps.snapshot(),
            text_bytes: self.text_bytes.snapshot(),
            list_items: self.list_items.snapshot(),
            console_input_bytes: self.console_input_bytes.snapshot(),
            console_output_bytes: self.console_output_bytes.snapshot(),
            frames_entered: self.frames_entered,
            peak_call_depth: self.peak_call_depth,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn denied_charge_preserves_remaining_and_does_not_wrap() {
        let mut counter = BudgetCounter::new(usize::MAX);
        assert!(counter.try_charge(usize::MAX - 1));
        assert!(!counter.try_charge(2));
        assert_eq!(counter.remaining(), 1);
        assert_eq!(counter.snapshot().charged, usize::MAX - 1);
        assert!(counter.try_charge(1));
        assert!(counter.try_charge(0));
        assert!(!counter.try_charge(1));
        assert_eq!(
            counter.snapshot(),
            CounterUsage {
                limit: usize::MAX,
                charged: usize::MAX,
                denied_charge: true,
            }
        );
    }

    #[test]
    fn effective_console_input_limit_and_frame_high_water_mark_are_exact() {
        let limits = RuntimeLimits {
            max_total_input_bytes: 100,
            ..RuntimeLimits::default()
        };
        let mut ledger = BudgetLedger::new(limits, 30);
        ledger.enter_frame(1);
        ledger.enter_frame(2);
        ledger.enter_frame(1);
        let usage = ledger.snapshot();
        assert_eq!(usage.console_input_bytes.limit, 30);
        assert_eq!(usage.console_input_bytes.charged, 0);
        assert_eq!(usage.frames_entered, 3);
        assert_eq!(usage.peak_call_depth, 2);
        assert_eq!(usage.steps.charged, 0);
    }
}
