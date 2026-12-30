"""Test evidence validation without requiring the Rust fixture."""
import copy
import unittest

from backend_codec_profile import (
    BATCH, DELAY_NS, GUARD_NS, KINDS, MAX_CALLS, SAMPLES, SHAPES, WARMUPS,
    classify, summarize, validate,
)


def fixture(workload="decode_escaped"):
    input_bytes, output_bytes = SHAPES[workload]
    rows = [{
        "kind": "protocol", "workload": workload, "version": "E4.3b-v1",
        "warmups": WARMUPS, "samples": SAMPLES, "batch": BATCH,
        "delay_ns": DELAY_NS, "guard_ns": GUARD_NS, "max_calls": MAX_CALLS,
        "input_bytes": input_bytes, "output_bytes": output_bytes,
    }]
    for index in range(WARMUPS + SAMPLES):
        for kind in KINDS:
            row = {"kind": kind, "workload": workload, "sample": index,
                   "warmup": index < WARMUPS}
            if kind == "latency":
                row["latency_ns"] = [10 if index >= WARMUPS else 999] * BATCH
            else:
                row.update(
                    call_start_ns=DELAY_NS - 20, call_end_ns=DELAY_NS + 50,
                    signal_before_ns=DELAY_NS, signal_after_ns=DELAY_NS + (5 if kind == "cancel" else 0),
                    completed_calls=3,
                    exit="Cancelled" if kind == "cancel" else "DeadlineExceeded",
                )
            rows.append(row)
    return rows


class CodecProfileTests(unittest.TestCase):
    def test_all_shapes_and_warmup_exclusion(self):
        for workload in SHAPES:
            rows = fixture(workload)
            self.assertIsNone(validate(rows, workload))
            report = summarize(rows)
            self.assertEqual(report["codec_latency"]["count"], SAMPLES * BATCH)
            self.assertEqual(report["codec_latency"]["max_ns"], 10)
            self.assertIsNone(report["codec_latency"]["p99_ns"])
            self.assertEqual(report["cancel"]["active_lag_lower_ns"]["p50_ns"], 45)
            self.assertEqual(report["cancel"]["active_lag_upper_ns"]["p50_ns"], 50)
            self.assertEqual(report["deadline"]["active_lag_upper_ns"]["p50_ns"], 50)

    def test_duplicate_and_missing_rows(self):
        rows = fixture()
        self.assertIsNotNone(validate(rows[:-1], "decode_escaped"))
        self.assertIsNotNone(validate(rows + [rows[-1]], "decode_escaped"))
        self.assertIsNotNone(validate(rows + [rows[0]], "decode_escaped"))

    def test_protocol_and_workload_mismatch(self):
        rows = fixture()
        rows[0]["input_bytes"] -= 1
        self.assertIsNotNone(validate(rows, "decode_escaped"))
        self.assertIsNotNone(validate(fixture(), "encode_escaped"))

    def test_malformed_batch_or_sample(self):
        for key, value in (("latency_ns", [True] * BATCH), ("latency_ns", [1]),
                           ("sample", True), ("warmup", 1)):
            rows = fixture()
            rows[1][key] = value
            self.assertIsNotNone(validate(rows, "decode_escaped"))

    def test_ambiguous_overlap_and_pre_call_not_in_active_series(self):
        rows = fixture()
        for row in rows:
            if row["kind"] == "cancel":
                row.update(call_start_ns=DELAY_NS + 10)
            elif row["kind"] == "deadline":
                row.update(call_start_ns=DELAY_NS)
        self.assertIsNone(validate(rows, "decode_escaped"))
        report = summarize(rows)
        self.assertEqual(report["cancel"]["classifications"], {"before_call": SAMPLES})
        self.assertEqual(report["deadline"]["classifications"], {"boundary_or_clock_tie": SAMPLES})
        self.assertEqual(report["cancel"]["active_lag_upper_ns"]["count"], 0)

    def test_signal_bracket_can_end_after_call(self):
        rows = fixture()
        row = rows[2]
        row["signal_after_ns"] = row["call_end_ns"] + 1
        self.assertIsNone(validate(rows, "decode_escaped"))
        self.assertEqual(classify(row), "boundary_or_clock_tie")

    def test_reject_impossible_interruption_data(self):
        for key, value in (("exit", "DeadlineExceeded"), ("call_end_ns", 0),
                           ("signal_after_ns", 0), ("completed_calls", MAX_CALLS)):
            rows = fixture()
            rows[2][key] = value
            self.assertIsNotNone(validate(rows, "decode_escaped"))
        rows = fixture()
        rows[3]["signal_after_ns"] += 1
        self.assertIsNotNone(validate(rows, "decode_escaped"))

    def test_empty_and_invalid_input(self):
        self.assertIsNotNone(validate([], "decode_escaped"))
        self.assertIsNotNone(validate([None], "decode_escaped"))
        self.assertEqual(summarize([])["codec_latency"]["count"], 0)

    def test_no_latency_gate(self):
        rows = copy.deepcopy(fixture())
        rows[1]["latency_ns"] = [10**12] * BATCH
        self.assertIsNone(validate(rows, "decode_escaped"))


if __name__ == "__main__":
    unittest.main()
