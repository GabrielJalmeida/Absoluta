import json
import tempfile
import unittest
from pathlib import Path
from zipfile import ZipFile

import compare_xml_attributes as c


class XmlPairTests(unittest.TestCase):
    def test_only_original_xml_is_restored(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            codec = root / c.pair.CODEC
            file = codec / c.FILE
            file.parent.mkdir(parents=True)
            file.write_bytes(b"candidate")
            sentinel = file.with_name("decode.rs")
            sentinel.write_bytes(b"not changed")
            result = c.restore(root)
            self.assertEqual(c.digest(root), result)
            self.assertEqual(sentinel.read_bytes(), b"not changed")

    def test_corrupt_baseline_does_not_touch_source(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            file = root / c.pair.CODEC / c.FILE
            file.parent.mkdir(parents=True)
            file.write_bytes(b"candidate")
            bad = root / "bad.zip"
            with ZipFile(bad, "w") as z:
                z.writestr("sha256.json", json.dumps({c.FILE: "bad"}))
                z.writestr(c.FILE, b"unexpected")
            with self.assertRaises(RuntimeError):
                c.restore(root, bad)
            self.assertEqual(file.read_bytes(), b"candidate")

    def test_pairing_and_medians(self):
        self.assertEqual(c.orders()[:2], [(c.OLD, c.NEW), (c.NEW, c.OLD)])
        def sample(total):
            return {n: {"total_ns": total, "read_ns": total - 5} for n in c.bench.SIZES}
        result = c.summarize({c.OLD: [sample(100), sample(110), sample(120)],
                              c.NEW: [sample(90), sample(100), sample(110)]})
        self.assertAlmostEqual(result[0]["reduction_pct"], 100 * (1 - 100 / 110))
        self.assertAlmostEqual(result[0]["paired_median_ratio"], 100 / 110)


if __name__ == "__main__":
    unittest.main()
