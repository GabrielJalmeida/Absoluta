"""Host-side regression tests for the isolated CLI instrumentation."""
import unittest

import profile_data_cli as p


def example_trace(inspect=False):
    phases = {"open": [100], "diagnostic": [50], "run": [5000], "check": [100],
              "preflight": [50], "admit": [200], "evaluate": [3000],
              "read": [500], "seal": [100], "reserve_sync": [100],
              "journal_sync": [20] * (3 if inspect else 6)}
    if not inspect:
        phases.update(write=[800], stage_sync=[90])
    return "\n".join(f"ABS_PROFILE_F4D6F {name} {ns}" for name, values in phases.items() for ns in values)


class CliProfileTests(unittest.TestCase):
    def test_counts_and_nested_accounting(self):
        events, totals = p.parse_phases(example_trace(), False)
        self.assertEqual(len(events["journal_sync"]), 6)
        self.assertEqual(totals["evaluate_excluding_file_ports"], 1700)
        self.assertEqual(totals["sync_total"], 310)
        self.assertEqual(totals["run_unattributed"], 1550)
        _, inspect = p.parse_phases(example_trace(True), True)
        self.assertEqual(inspect["evaluate_excluding_file_ports"], 2500)
        self.assertEqual(inspect["sync_total"], 160)

    def test_rejects_missing_duplicate_unknown_and_impossible_phase(self):
        trace = example_trace()
        for invalid in (
            trace.replace("ABS_PROFILE_F4D6F read 500\n", ""),
            trace + "\nABS_PROFILE_F4D6F read 1",
            trace + "\nwarning: unexpected",
            trace.replace("ABS_PROFILE_F4D6F evaluate 3000", "ABS_PROFILE_F4D6F evaluate 1"),
        ):
            with self.subTest(invalid=invalid[-40:]), self.assertRaises(RuntimeError):
                p.parse_phases(invalid, False)

    def test_adapter_anchors_and_no_second_instrumentation(self):
        source_path = p.compare.ROOT / p.ADAPTER
        original = source_path.read_bytes()
        result = p.instrument(original.decode("utf-8-sig"))
        self.assertEqual(source_path.read_bytes(), original)
        for label in ("open", "diagnostic", "run", "read", "write", "check", "preflight",
                      "admit", "evaluate", "seal", "reserve_sync", "journal_sync", "stage_sync"):
            self.assertEqual(result.count(f'"{label}", ||') + result.count(f'new("{label}")'), 1)
        self.assertIn('f4d6f_phase("check", || project.source.checked(ai.is_some()))', result)
        self.assertIn('f4d6f_phase("evaluate", || run_program_with_file_port(&checked, host, limits, capabilities, port_config))', result)
        self.assertIn("run_program_with_live_ai(&checked, host, limits, capabilities, port_config, session)", result)
        self.assertEqual(result.count(".sync_all()"), original.count(b".sync_all()"))
        self.assertEqual(result.count("f4d6f_dump ="), 1)
        with self.assertRaises(RuntimeError):
            p.instrument(result)

    def test_summary_uses_medians_not_sum_of_medians(self):
        values = [
            {"wall_ms": 25, "totals_ns": {"a": 100, "b": 0, "sum": 100}},
            {"wall_ms": 7, "totals_ns": {"a": 0, "b": 100, "sum": 100}},
            {"wall_ms": 9, "totals_ns": {"a": 0, "b": 0, "sum": 0}},
        ]
        result = p.summary(values)
        self.assertEqual(result["wall_ms"], 9)
        self.assertEqual(result["wall_range_ms"], [7, 25])
        self.assertEqual(result["phase_ms"]["sum"], 0.0001)

    def test_anchor_rejects_ambiguity(self):
        for text in ("nothing", "anchor anchor"):
            with self.assertRaises(RuntimeError):
                p.edit_once(text, r"anchor", "replacement")


if __name__ == "__main__":
    unittest.main()
