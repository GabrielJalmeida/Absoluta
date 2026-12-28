import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from data_benchmark import (
    corpus, csv_bytes, input_bytes, measured_group, preview, program, validate_output,
)
from data_worker import checked_row, records, unique_object, write_csv


class DataBenchmarkTests(unittest.TestCase):
    def test_fixture_sizes_and_boolean_order(self):
        for n in (100, 1000, 10000):
            rows = corpus(n)
            self.assertEqual(rows[0], ["00001", "João & Ana", 21, True])
            self.assertEqual(len([row for row in rows if row[3]]), n // 2)
            for fmt in ("csv", "json", "xlsx"):
                self.assertLessEqual(len(input_bytes(fmt, n)), 1024 * 1024)

    def test_strict_types(self):
        for row in (["00001", "Ana", True, True], [1, "Ana", 21, True],
                    ["00001", "Ana", 21, 1], ["00001", "Ana", 21.5, True]):
            with self.assertRaises(ValueError):
                checked_row(row, excel=True)
        self.assertEqual(checked_row(["00001", "Ana", 21.0, True], excel=True)[2], 21)
        with self.assertRaises(ValueError):
            unique_object([("id", "00001"), ("id", "00002")])

    def test_json_reads_full_input_before_filtering(self):
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "input.json"
            path.write_bytes(input_bytes("json", 100))
            self.assertEqual(records("stdlib-json", path), corpus(100))
            path.write_bytes(b'[{"id":"00001","nome":"Ana","idade":true,"ativo":false}]')
            with self.assertRaises(ValueError):
                records("stdlib-json", path)

    def test_output_is_exclusive_and_exact(self):
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "output.csv"
            rows = corpus(100)
            write_csv(path, rows)
            self.assertEqual(path.read_bytes(), csv_bytes([r for r in rows if r[3]]))
            with self.assertRaises(FileExistsError):
                write_csv(path, rows)

    def test_program_scope_and_preview(self):
        self.assertIn('sheet: "Clientes" columns:', program("xlsx", False))
        self.assertNotIn("save", program("xlsx", True))
        self.assertIn('"00001"\t"João & Ana"\t21\ttrue\n', preview("xlsx", corpus(100)))
        self.assertIn('"00001"\t"João & Ana"\t"21"\t"true"\n', preview("csv", corpus(100)))
        self.assertTrue(preview("json", corpus(100)).endswith("Rows: 100 (showing 10)\n"))

    def test_oracle_rejects_loss_and_wrong_order(self):
        rows = corpus(100)
        raw = input_bytes("json", 100)
        result = {"exit": 0, "stdout": "", "stderr": ""}
        with tempfile.TemporaryDirectory() as d:
            p = Path(d)
            (p / "entrada").mkdir()
            (p / "saida").mkdir()
            (p / "entrada/clientes.json").write_bytes(raw)
            target = p / "saida/ativos.csv"
            write_csv(target, rows)
            self.assertEqual(validate_output(p, "json", rows, raw, result, False)["rows"], 50)
            target.write_bytes(target.read_bytes().replace(b"00001", b"1", 1))
            with self.assertRaises(RuntimeError):
                validate_output(p, "json", rows, raw, result, False)

    def test_preview_must_match_and_write_nothing(self):
        rows = corpus(100)
        raw = input_bytes("csv", 100)
        with tempfile.TemporaryDirectory() as d:
            p = Path(d)
            (p / "entrada").mkdir()
            (p / "saida").mkdir()
            (p / "entrada/clientes.csv").write_bytes(raw)
            output = {"exit": 0, "stdout": preview("csv", rows), "stderr": ""}
            validate_output(p, "csv", rows, raw, output, True)
            with self.assertRaises(RuntimeError):
                validate_output(p, "csv", rows, raw, dict(output, stdout="wrong"), True)
            (p / "saida/unexpected").write_text("x")
            with self.assertRaises(RuntimeError):
                validate_output(p, "csv", rows, raw, output, True)

    def test_failed_warmup_prevents_timing(self):
        with patch("data_benchmark.one", side_effect=RuntimeError("wrong")) as runner:
            with self.assertRaises(RuntimeError):
                measured_group("absoluta", None, "json", 100, b"", False, 7, True)
            self.assertEqual(runner.call_count, 1)

    def test_independent_memory_pass(self):
        with patch("data_benchmark.one", return_value={"ms": 1.0}) as runner:
            group = measured_group("absoluta", None, "json", 100, b"", False, 7, True)
            self.assertEqual(runner.call_count, 9)
            self.assertEqual(len(group["samples"]), 7)
            self.assertTrue(runner.call_args.args[-1])


if __name__ == "__main__":
    unittest.main()
