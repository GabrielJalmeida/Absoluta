import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
from zipfile import ZipFile

import compare_fs as c


class FsComparisonTests(unittest.TestCase):
    def test_expected_groups(self):
        specs = c.pair.block_specs()
        self.assertEqual(len(set(specs)), 15)
        self.assertEqual(sum(len(c.participants(f, i)) for f, _, i in specs), 33)
        self.assertEqual(c.participants("xlsx", False), (c.CANDIDATE, c.ORIGINAL, "calamine"))

    def test_baseline_changes_only_three_files_and_checks_hashes(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in c.FILES:
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(b"candidate")
            unrelated = root / "Cargo.lock"
            unrelated.write_bytes(b"locked")
            expected = c.restore_baseline(root)
            self.assertEqual(c.source_hashes(root), expected)
            self.assertEqual(unrelated.read_bytes(), b"locked")
            bad = root / "bad.zip"
            with ZipFile(c.BASELINE) as original, ZipFile(bad, "w") as archive:
                for name in original.namelist():
                    archive.writestr(name, b"changed" if name == c.FILES[0] else original.read(name))
            with self.assertRaises(RuntimeError):
                c.restore_baseline(root, bad)
            self.assertEqual(c.source_hashes(root), expected)

    def test_warmup_failure_prevents_all_timing(self):
        with patch.object(c.bench, "input_bytes", return_value=b"fixture"), patch.object(
            c.bench, "one", side_effect=RuntimeError("oracle failed")
        ) as call:
            with self.assertRaises(RuntimeError):
                c.measure("xlsx", 100, False, {}, 7, 10)
            self.assertEqual(call.call_count, 1)

    def test_pairs_oracles_rss_and_reference_target(self):
        binaries = {c.CANDIDATE: Path("new"), c.ORIGINAL: Path("old")}

        def run(engine, binary, fmt, n, raw, inspect, memory):
            if memory:
                return {"rss_samples": 1, "sampled_tree_rss_peak_bytes": 1024}
            return {"ms": 8 if binary == binaries[c.CANDIDATE] else 10 if binary else 9}

        with patch.object(c.bench, "input_bytes", return_value=b"fixture"), patch.object(
            c.bench, "one", side_effect=run
        ) as call:
            result = c.measure("xlsx", 100, False, binaries, 7, 10)
            self.assertEqual(call.call_count, 27)
            self.assertTrue(all(not x.args[-1] for x in call.call_args_list[:-3]))
            self.assertTrue(all(x.args[-1] for x in call.call_args_list[-3:]))
        self.assertAlmostEqual(result["reduction_pct"], 20)
        self.assertAlmostEqual(result["paired_median_ratio"], .8)
        self.assertTrue(result["target_at_least_5pct"])

    def test_empty_rss_fails(self):
        with patch.object(c.bench, "input_bytes", return_value=b"fixture"), patch.object(
            c.bench, "one", return_value={"ms": 1, "rss_samples": 0,
                                        "sampled_tree_rss_peak_bytes": None}
        ):
            with self.assertRaises(RuntimeError):
                c.measure("csv", 100, True, {}, 3, 10)


if __name__ == "__main__":
    unittest.main()
