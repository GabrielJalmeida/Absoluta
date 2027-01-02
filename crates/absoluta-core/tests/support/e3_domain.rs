//! Test-only F6g.3 checked catalog workload. Nothing is persisted or
//! published to a shared catalog. The continuation owns only bounded JSON.
use std::time::Instant;

use absoluta_core::RuntimeLimits;
use absoluta_core::backend_codec::CodecLimits;
use absoluta_core::backend_codec::domain::{decode_arguments, encode_return};
use absoluta_core::backend_control::{CancellationToken, InvocationControl};
use absoluta_core::backend_project::ModuleProject;
use absoluta_core::backend_usage::InvocationUsage;
use serde_json::{Value, json};

const SOURCE: &str = include_str!("../../../absoluta-server/fixtures/domain_http.abs");
const ITEMS: usize = 32;
const TARGET: usize = 15;
const WIRE_CAP: usize = 16 * 1024;
pub(super) const RESERVED_BYTES: usize = 64 * 1024;
const LIMITS: RuntimeLimits = RuntimeLimits {
    max_steps: 100_000,
    max_text_bytes: 4096,
    max_total_text_bytes: 128 * 1024,
    max_output_bytes: 0,
    max_input_bytes: 0,
    max_total_input_bytes: 0,
    max_list_items: 64,
    max_total_list_items: 16 * 1024,
    max_call_depth: 16,
};
const CODEC: CodecLimits = CodecLimits {
    max_request_bytes: WIRE_CAP,
    max_response_bytes: WIRE_CAP,
    max_arguments: 2,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Accounting {
    pub(super) invocations: usize,
    pub(super) steps: usize,
    pub(super) text_bytes: usize,
    pub(super) list_items: usize,
}

// The evaluator's cumulative allowances carry across both stages. Codec
// limits are separate per-call boundary checks, not evaluator heap charges.
pub(super) struct State {
    remaining: RuntimeLimits,
    invocations: usize,
    continuation: Option<Vec<u8>>,
}

impl State {
    pub(super) fn new() -> Self {
        Self {
            remaining: LIMITS,
            invocations: 0,
            continuation: None,
        }
    }

    fn charge(&mut self, usage: InvocationUsage) {
        assert_eq!(usage.steps.limit, self.remaining.max_steps);
        assert_eq!(usage.text_bytes.limit, self.remaining.max_total_text_bytes);
        assert_eq!(usage.list_items.limit, self.remaining.max_total_list_items);
        assert_eq!(usage.console_input_bytes.charged, 0);
        assert_eq!(usage.console_output_bytes.charged, 0);
        self.remaining.max_steps -= usage.steps.charged;
        self.remaining.max_total_text_bytes -= usage.text_bytes.charged;
        self.remaining.max_total_list_items -= usage.list_items.charged;
        self.invocations += 1;
    }

    pub(super) fn accounting(&self) -> Accounting {
        Accounting {
            invocations: self.invocations,
            steps: LIMITS.max_steps - self.remaining.max_steps,
            text_bytes: LIMITS.max_total_text_bytes - self.remaining.max_total_text_bytes,
            list_items: LIMITS.max_total_list_items - self.remaining.max_total_list_items,
        }
    }

    pub(super) fn clear(&mut self) {
        self.continuation = None;
    }

    pub(super) fn has_continuation(&self) -> bool {
        self.continuation.is_some()
    }
}

pub(super) struct DomainFixture {
    project: ModuleProject,
}

impl DomainFixture {
    pub(super) fn new() -> Self {
        let project =
            ModuleProject::load_with("estoque", &["atualizar", "listar"], |name, limit| {
                (name == "estoque.abs" && SOURCE.len() <= limit).then(|| SOURCE.as_bytes().to_vec())
            })
            .unwrap();
        Self { project }
    }

    // For this fixed valid fixture, only cooperative cancellation/deadline
    // may terminate a job early; all other errors invalidate the experiment.
    fn invoke(
        &self,
        name: &str,
        body: &[u8],
        state: &mut State,
        token: &CancellationToken,
        deadline: Instant,
    ) -> Result<Value, ()> {
        assert!(body.len() <= WIRE_CAP);
        let control = InvocationControl::new(token.clone(), deadline);
        let limits = state.remaining;
        let contract = self
            .project
            .export_domain_contract("estoque", "estoque", name)
            .unwrap();
        let arguments =
            decode_arguments(&contract, body, CODEC, limits, &control).map_err(|_| ())?;
        let report = self
            .project
            .invoke_domain_export("estoque", "estoque", name, arguments, limits, &control)
            .unwrap();
        if let Some(usage) = report.usage {
            state.charge(usage);
        }
        let value = report.outcome.map_err(|_| ())?;
        let encoded = encode_return(&contract, &value, CODEC, limits, &control).map_err(|_| ())?;
        assert!(encoded.len() <= WIRE_CAP);
        Ok(serde_json::from_slice(&encoded).unwrap())
    }

    pub(super) fn prepare(
        &self,
        quantity: i64,
        state: &mut State,
        token: &CancellationToken,
        deadline: Instant,
    ) -> Result<(), ()> {
        assert!(!state.has_continuation());
        let original: Vec<Value> = (1..=ITEMS)
            .map(|id| json!({"id":id,"nome":format!("p{id}"),"quantidade":id}))
            .collect();
        let changed = json!({"id":TARGET+1,"nome":"atualizado","quantidade":quantity});
        let arguments = serde_json::to_vec(&json!([&original, &changed])).unwrap();
        let actual = self.invoke("atualizar", &arguments, state, token, deadline)?;
        let mut expected = original;
        expected[TARGET] = changed;
        assert_eq!(actual, json!({"ok":&expected}));
        // Carry the actual checked result, not a fresh reconstructed input.
        let continuation = serde_json::to_vec(&json!([&actual["ok"]])).unwrap();
        assert!(continuation.len() <= WIRE_CAP);
        state.continuation = Some(continuation);
        Ok(())
    }

    pub(super) fn resume(
        &self,
        quantity: i64,
        state: &mut State,
        token: &CancellationToken,
        deadline: Instant,
    ) -> Result<i64, ()> {
        let continuation = state.continuation.take().expect("prepared domain value");
        let expected: Value = serde_json::from_slice(&continuation).unwrap();
        let actual = self.invoke("listar", &continuation, state, token, deadline)?;
        assert_eq!(actual, expected[0]);
        let rows = actual.as_array().unwrap();
        assert_eq!(rows.len(), ITEMS);
        let result = rows[TARGET]["quantidade"].as_i64().unwrap();
        assert_eq!(result, quantity);
        Ok(result)
    }
}
