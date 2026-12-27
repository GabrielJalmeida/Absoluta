"""Harness regressions; no optional package or Absoluta binary required."""
import tempfile
from types import SimpleNamespace
import unittest
from pathlib import Path

from csv_benchmark import (PROGRAM, aggregate, corpus, csv_bytes, digest,
                           fixture, one, probe, probe_cases, tree_rss_sample,
                           eligible_for_probes)
from csv_worker import typed_csv, typed_record, polars_read_options


class BenchmarkTests(unittest.TestCase):
    def test_generator_preserves_semantics_and_order(self):
        data, expected_bytes, expected = corpus(100)
        self.assertEqual(len(expected), 66)
        self.assertEqual(expected[0], ["0000001", "", True, -49])
        self.assertEqual(expected[1], ["0000002", "João", True, -48])
        self.assertIn(b'"linha\nseguinte"', data)
        self.assertIn(b'NA', data)
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "expected.csv"
            path.write_bytes(expected_bytes)
            self.assertEqual(typed_csv(path), expected)

    def test_timed_corpora_are_within_declared_limits(self):
        for n in [100, 1000, 10000]:
            data, expected_bytes, expected = corpus(n)
            self.assertLessEqual(len(data), 1024 * 1024)
            self.assertLessEqual(len(expected_bytes), 1024 * 1024)
            self.assertEqual(len(expected), n - (n + 2) // 3)

    def test_digest_preserves_typed_values_and_order(self):
        self.assertNotEqual(digest([["001", "", True, 1]]),
                            digest([["1", "", True, 1]]))
        self.assertNotEqual(digest([["a"], ["b"]]), digest([["b"], ["a"]]))
        self.assertNotEqual(digest([True]), digest(["true"]))

    def test_reference_requires_typed_fields(self):
        for bad in [" 1", "1.0", "1_000", "9223372036854775808"]:
            with self.assertRaises(ValueError):
                typed_record(["id", "name", "true", bad])
        with self.assertRaises(ValueError):
            typed_record(["id", "name", "True", "1"])
        self.assertEqual(typed_record(["0001", "NA", "false", "-1"]),
                         ["0001", "NA", False, -1])

    def test_fixture_has_no_existing_output_and_no_console_program(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            project = fixture(root, b"data")
            self.assertEqual((project / "entrada/clientes.csv").read_bytes(), b"data")
            self.assertFalse((project / "saida/ativos.csv").exists())
            self.assertEqual((project / "programa.abs").read_text(), PROGRAM)
            self.assertNotIn("show ", PROGRAM)
            self.assertNotIn("ask ", PROGRAM)

    def test_correctness_gates_measurement(self):
        raw, expected_bytes, expected = corpus(10)
        sample = one("stdlib", None, raw, expected_bytes, expected)
        self.assertEqual(sample["digest"], digest(expected))
        self.assertIsNone(sample["setup_ms"])
        with self.assertRaisesRegex(RuntimeError, "typed rows differ"):
            one("stdlib", None, raw, expected_bytes, expected[::-1])

    def test_reference_probe_reports_overwrite_not_success_of_no_clobber(self):
        cases = {case[0]: case for case in probe_cases()}
        observation = probe("stdlib", None, cases["existing_destination"])
        self.assertEqual(observation["destination"], "overwritten")
        self.assertTrue(observation["input_preserved"])
        self.assertEqual(probe("stdlib", None, cases["missing_write_grant"])["outcome"],
                         "not_applicable")

    def test_empty_output_and_median(self):
        cases = {case[0]: case for case in probe_cases()}
        for name in ("header_only", "all_inactive"):
            self.assertEqual(probe("stdlib", None, cases[name])["outcome"], "correct_empty")
        self.assertEqual(csv_bytes([]), b"id,nome,ativo,centavos\n")
        stats = aggregate([{"ms": 2, "setup_ms": 10}, {"ms": 8, "setup_ms": 20}])
        self.assertEqual(stats["median_ms"], 5)
        self.assertEqual(stats["journal_init_median_ms"], 15)


    def test_polars_1_legacy_options_preserve_one_thread(self):
        signature = {"separator", "has_header", "ignore_errors", "schema",
                     "missing_utf8_is_empty_string", "n_threads", "truncate_ragged_lines"}
        options = polars_read_options(signature, 1)
        self.assertEqual(options["n_threads"], 1)
        self.assertTrue(options["missing_utf8_is_empty_string"])
        self.assertFalse(options["truncate_ragged_lines"])
        self.assertNotIn("extra_columns", options)

    def test_polars_2_uses_pool_not_removed_parameter(self):
        signature = {"separator", "has_header", "ignore_errors", "schema",
                     "empty_string_is_null", "extra_columns", "missing_columns",
                     "truncate_ragged_lines"}
        options = polars_read_options(signature, 1)
        self.assertNotIn("n_threads", options)
        self.assertNotIn("truncate_ragged_lines", options)
        self.assertFalse(options["empty_string_is_null"])
        self.assertEqual(options["extra_columns"], "raise")
        self.assertEqual(options["missing_columns"], "raise")
        with self.assertRaisesRegex(RuntimeError, "one Polars thread"):
            polars_read_options(signature, 4)
        with self.assertRaisesRegex(RuntimeError, "unsupported Polars CSV signature"):
            polars_read_options(set(), 1)

    def test_process_tree_counts_python_child_and_deduplicates(self):
        class Missing(Exception):
            pass

        class Denied(Exception):
            pass

        errors = SimpleNamespace(NoSuchProcess=Missing, AccessDenied=Denied)

        def process(pid, rss, children=()):
            return SimpleNamespace(pid=pid, memory_info=lambda: SimpleNamespace(rss=rss),
                                   children=lambda recursive: children)

        child = process(2, 80)
        root = process(1, 4, [child, child])
        self.assertEqual(tree_rss_sample(root, errors), (84, 4, 2))

        def vanished():
            raise Missing()

        child.memory_info = vanished
        self.assertIsNone(tree_rss_sample(root, errors))
        self.assertIsNone(tree_rss_sample(process(1, 0), errors))

    def test_negative_probes_require_healthy_positive_worker(self):
        cases = [{"results": {"polars": {"valid": False}, "stdlib": {"valid": True}}},
                 {"results": {"polars": {"valid": True}, "stdlib": {"valid": True}}}]
        self.assertFalse(eligible_for_probes(cases, "polars"))
        self.assertTrue(eligible_for_probes(cases, "stdlib"))
        self.assertFalse(eligible_for_probes([], "polars"))


if __name__ == "__main__":
    unittest.main()
