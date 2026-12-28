import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import data_compare as compare


class ComparisonTests(unittest.TestCase):
    def test_full_matrix_has_42_groups(self):
        specs = compare.block_specs()
        self.assertEqual(len(specs), 15)
        self.assertEqual(len(set(specs)), 15)
        self.assertEqual(sum(len(compare.participants(fmt, inspect)) for fmt, _, inspect in specs), 42)

    def test_rotation_balances_positions_and_is_reproducible(self):
        engines = ["a", "b", "c", "d", "e"]
        orders = compare.rotated_orders(engines, 10, 42)
        self.assertEqual(orders, compare.rotated_orders(engines, 10, 42))
        for position in range(len(engines)):
            self.assertEqual(sorted(row[position] for row in orders), sorted(engines * 2))

    def test_oracle_failure_aborts_warmup(self):
        with patch("data_compare.bench.one", side_effect=RuntimeError("bad")) as run:
            with self.assertRaises(RuntimeError):
                compare.measured_block("json", 100, False, {}, 7, 1)
            self.assertEqual(run.call_count, 1)

    def test_timing_and_memory_are_separate_and_paired(self):
        binaries = {compare.CANDIDATE: Path("candidate"), compare.ORIGINAL: Path("baseline")}
        def run(engine, binary, fmt, n, raw, inspect, memory):
            ms = 10 if binary == binaries[compare.CANDIDATE] else 20
            return {"ms": None, "rss_samples": 5, "sampled_tree_rss_peak_bytes": 1000} if memory else {"ms": ms}
        with patch("data_compare.bench.one", side_effect=run) as runner:
            groups, orders = compare.measured_block("xlsx", 100, False, binaries, 7, 123)
            self.assertEqual(len(groups), 5)
            self.assertEqual(runner.call_count, 45)
            self.assertTrue(all(not call.args[-1] for call in runner.call_args_list[:-5]))
            self.assertTrue(all(call.args[-1] for call in runner.call_args_list[-5:]))
            self.assertEqual(len(orders["timed_orders"]), 7)
            summary = compare.summarize(groups)
            self.assertEqual(summary["reduction_pct"], 50)
            self.assertEqual(summary["paired_median_ratio"], 0.5)
            self.assertTrue(summary["target_at_least_5pct"])

    def test_empty_memory_observation_is_not_accepted(self):
        with patch("data_compare.bench.one", return_value={"ms": 1, "rss_samples": 0,
                                                           "sampled_tree_rss_peak_bytes": None}):
            with self.assertRaises(RuntimeError):
                compare.measured_block("csv", 100, True, {}, 3, 1)

    def test_baseline_restore_changes_only_whitelisted_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            codec = root / compare.CODEC
            for name in compare.REPLACED:
                path = codec / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(b"candidate")
            unchanged = codec / "src/lib.rs"
            unchanged.write_bytes(b"unchanged")
            baseline = compare.restore_baseline(root)
            self.assertEqual(compare.source_hashes(root), baseline)
            self.assertEqual(unchanged.read_bytes(), b"unchanged")


if __name__ == "__main__":
    unittest.main()
