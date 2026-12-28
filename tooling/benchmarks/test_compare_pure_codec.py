import tempfile
import unittest
from pathlib import Path
import compare_pure_codec as p


def trace(total=100):
    return "\n".join(
        f"CORE_PROFILE rows={n} samples=7 read_ns={total - 10} filter_ns=2 save_ns=4 total_ns={total} min_ns={total-5} max_ns={total+5}"
        for n in p.bench.SIZES)


class PurePairTests(unittest.TestCase):
    def test_parses_all_sizes_and_rejects_incomplete_or_invalid(self):
        self.assertEqual(p.parse(trace())[10000]["total_ns"], 100)
        for raw in (trace().splitlines()[0], trace() + "\n" + trace(), trace().replace("samples=7", "samples=6"),
                    trace().replace("min_ns=95", "min_ns=101")):
            with self.assertRaises(RuntimeError):
                p.parse(raw)

    def test_pair_order_and_statistics(self):
        self.assertEqual(p.orders()[:2], [(p.OLD, p.NEW), (p.NEW, p.OLD)])
        old = [p.parse(trace(100)), p.parse(trace(120)), p.parse(trace(110))]
        new = [p.parse(trace(80)), p.parse(trace(100)), p.parse(trace(90))]
        result = p.summarize({p.OLD: old, p.NEW: new})
        self.assertEqual(result[0]["baseline_ms"], 110 / 1e6)
        self.assertEqual(result[0]["candidate_ms"], 90 / 1e6)
        self.assertAlmostEqual(result[0]["paired_median_ratio"], 90 / 110)

    def test_restore_changes_only_the_four_files(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for name in p.FILES:
                path = root / p.compare.CODEC / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(b"candidate")
            sentinel = root / p.compare.CODEC / "untouched"
            sentinel.write_bytes(b"control")
            expected = p.restore(root)
            self.assertEqual(p.hashes(root), expected)
            self.assertEqual(sentinel.read_bytes(), b"control")


if __name__ == "__main__":
    unittest.main()
