"""Checks the bounded synthetic research harness, not the Absoluta runtime."""
import unittest
from io import BytesIO
from zipfile import ZipFile

import xlsx_reference_probe as probe


class ProbeTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.report = probe.run()

    def test_corpus_is_small_and_unique(self):
        entries = list(probe.fixtures())
        self.assertEqual(len(entries), 12)
        self.assertEqual(len({name for name, *_ in entries}), 12)
        for _, data, _, _ in entries:
            self.assertLessEqual(len(data), probe.MAX_FIXTURE)
            with ZipFile(BytesIO(data)) as z:
                self.assertIsNone(z.testzip())
                self.assertLessEqual(sum(i.file_size for i in z.infolist()),
                                     probe.MAX_FIXTURE)

    def test_positive_controls_and_formula_cache(self):
        probe.verify(self.report)

    def test_all_modes_report_each_case(self):
        for case in self.report["cases"]:
            for reader in ("openpyxl_formula_view", "openpyxl_cached_view",
                           "pandas_defaults", "pandas_object_no_default_na"):
                self.assertIn(case[reader]["status"], {"read", "error"})

    def test_incomplete_and_unhealthy_reports_are_rejected(self):
        with self.assertRaises(AssertionError):
            probe.verify({"cases": []})
        cases = [dict(c) for c in self.report["cases"]]
        for case in cases:
            if case["case"] == "typed_text_id":
                case["pandas_defaults"] = {"status": "error"}
        with self.assertRaises(AssertionError):
            probe.verify({"cases": cases})


if __name__ == "__main__":
    unittest.main()
