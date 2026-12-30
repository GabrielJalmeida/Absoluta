"""Check E4.2b evidence completeness, classification, and filtering."""
import copy
import unittest

from backend_boundary_profile import (
    BATCH, DEPTH, GROUPS, SAMPLES, TEXT_BYTES, WARMUPS, summarize, validate,
)


def fixture(workload="text"):
    reference = {
        "steps": 50, "text_bytes": 3 * TEXT_BYTES if workload == "text" else 0,
        "list_items": 20, "frames": DEPTH + 1 if workload == "frames" else 1,
        "peak_depth": DEPTH + 1 if workload == "frames" else 1,
    }
    rows = [{
        "kind": "protocol", "version": "E4.2b-v1", "workload": workload,
        "warmups": WARMUPS, "samples": SAMPLES, "benign_batch": BATCH,
        "signal_delay_ns": 2_000_000, "watchdog_ns": 5_000_000_000,
        "max_steps": 2_000_000, "max_total_text_bytes": 512 * 1024 * 1024,
        "max_text_bytes": TEXT_BYTES, "max_call_depth": 32,
        "max_total_list_items": 100_000,
        "input_text_bytes": TEXT_BYTES if workload == "text" else 0,
        "helper_depth": DEPTH if workload == "frames" else 0,
    }, {
        "kind": "full", "workload": workload, "invocation_ns": 100,
        "result": 512 if workload == "text" else 24_577,
        "usage": reference,
    }]
    for sample in range(WARMUPS + SAMPLES):
        for kind, scenario in GROUPS:
            row = {"kind": kind, "scenario": scenario, "workload": workload,
                   "sample": sample, "warmup": sample < WARMUPS}
            if kind == "benign":
                row["latency_ns"] = [5] * BATCH
            else:
                row.update(classification="active", lag_ns=2,
                           invocation_ns=100, usage=copy.deepcopy(reference))
                if scenario == "neighbor":
                    row.update(neighbor_full_overlap=True, neighbor_latency_ns=[6] * BATCH)
            rows.append(row)
    return rows


class ProfileTests(unittest.TestCase):
    def test_complete_both_workloads(self):
        for workload in ("text", "frames"):
            rows = fixture(workload)
            self.assertIsNone(validate(rows, workload))
            report = summarize(rows)
            self.assertEqual(report["cancel_idle"]["attempts"], SAMPLES)
            self.assertEqual(report["cancel_idle"]["active_lag"]["p50_ns"], 2)
            self.assertEqual(report["benign_full_overlap"]["count"], SAMPLES * BATCH)
            self.assertIsNone(report["benign_full_overlap"]["p99_ns"])

    def test_duplicate_missing_or_wrong_warmup_rejected(self):
        rows = fixture()
        self.assertIsNotNone(validate(rows[:-1], "text"))
        self.assertIsNotNone(validate(rows + [rows[-1]], "text"))
        rows[-1]["warmup"] = True
        self.assertIsNotNone(validate(rows, "text"))

    def test_target_evidence_and_partial_budget_required(self):
        rows = fixture("frames")
        sample = rows[-1]
        sample["usage"]["peak_depth"] = DEPTH - 1
        self.assertIsNotNone(validate(rows, "frames"))
        sample["classification"] = "early_active"
        sample["lag_ns"] = None
        self.assertIsNone(validate(rows, "frames"))
        sample["usage"]["steps"] = 51
        self.assertIsNotNone(validate(rows, "frames"))

    def test_completed_before_work_and_nonoverlap_not_latency_samples(self):
        rows = fixture()
        for row in rows:
            if row.get("scenario") == "idle":
                row.update(classification="before_work", usage=None, lag_ns=None)
            if row.get("scenario") == "neighbor":
                row.update(classification="completed", lag_ns=None, neighbor_full_overlap=False)
        self.assertIsNone(validate(rows, "text"))
        report = summarize(rows)
        self.assertEqual(report["cancel_idle"]["attempts"], SAMPLES)
        self.assertEqual(report["cancel_neighbor"]["active_lag"]["count"], 0)
        self.assertIsNone(report["cancel_idle"]["active_lag"]["p50_ns"])
        self.assertEqual(report["benign_full_overlap"]["eligible_batches"], 0)

    def test_invalid_schema_or_workload_rejected(self):
        rows = fixture()
        self.assertIsNotNone(validate(rows, "frames"))
        self.assertIsNotNone(validate(rows + [None], "text"))
        rows[-1]["lag_ns"] = -1
        self.assertIsNotNone(validate(rows, "text"))


if __name__ == "__main__":
    unittest.main()
