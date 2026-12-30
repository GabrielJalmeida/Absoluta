"""Synthetic tests for E4.1 summary accounting, not performance assertions."""
import unittest

from backend_control_profile import quantiles, summarize


class ControlProfileTests(unittest.TestCase):
    def test_nearest_rank_and_small_sample_p99(self):
        sample = quantiles([1, 2, 3, 4, 5])
        self.assertEqual(sample["p50_ns"], 3)
        self.assertEqual(sample["p95_ns"], 5)
        self.assertIsNone(sample["p99_ns"])
        self.assertIsNone(quantiles([])["p50_ns"])
        self.assertEqual(quantiles(list(range(1, 10_001)))["p99_ns"], 9900)

    def test_only_active_lag_and_full_overlap_are_eligible(self):
        rows = [
            {"kind": "cancel", "scenario": "idle", "classification": "active", "lag_ns": 9},
            {"kind": "cancel", "scenario": "idle", "classification": "before_work", "lag_ns": None},
            {"kind": "cancel", "scenario": "idle", "classification": "completed", "lag_ns": None},
            {"kind": "cancel", "scenario": "idle", "classification": "active", "lag_ns": 1000,
             "warmup": True},
            {"kind": "cancel", "scenario": "neighbor", "classification": "active", "lag_ns": 12,
             "neighbor_full_overlap": True, "neighbor_latency_ns": [10, 20]},
            {"kind": "cancel", "scenario": "neighbor", "classification": "completed", "lag_ns": None,
             "neighbor_full_overlap": False, "neighbor_latency_ns": [1, 2]},
            {"kind": "benign", "latency_ns": [5, 7]},
        ]
        result = summarize(rows)
        self.assertEqual(result["cancel_idle"]["attempts"], 3)
        self.assertEqual(result["cancel_idle"]["active_lag"]["count"], 1)
        self.assertEqual(result["cancel_idle"]["active_lag"]["p50_ns"], 9)
        self.assertEqual(result["benign_full_overlap"]["eligible_batches"], 1)
        self.assertEqual(result["benign_full_overlap"]["p95_ns"], 20)
        self.assertEqual(result["benign_isolated"]["count"], 2)

    def test_noncooperative_and_empty_measurements_are_not_success_latency(self):
        result = summarize([
            {"kind": "noncooperative", "blocked_until_explicit_release": True,
             "observed_after_release": True}
        ])
        self.assertEqual(result["noncooperative"]["blocked_and_observed"], 1)
        self.assertIsNone(result["cancel_idle"]["active_lag"]["p50_ns"])
        self.assertEqual(result["cancel_idle"]["attempts"], 0)


if __name__ == "__main__":
    unittest.main()
