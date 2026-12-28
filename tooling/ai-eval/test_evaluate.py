import json
import tempfile
import unittest
from pathlib import Path

from evaluate import (
    ABSTAIN, CATEGORIES, ROOT, decode_response, evaluate, load_corpus, load_predictions,
)


class EvaluationTests(unittest.TestCase):
    def test_frozen_corpus_balanced_unique(self):
        cases, digest = load_corpus(ROOT / "corpus_v1.json")
        self.assertEqual(len(cases), 144)
        self.assertEqual(len(digest), 64)
        self.assertEqual(len({c["text"] for c in cases}), 144)
        for split, count in (("dev", 6), ("test", 30)):
            for label in (*CATEGORIES, ABSTAIN):
                self.assertEqual(sum(c["split"] == split and c["expected"] == label for c in cases), count)

    def test_response_contract_strict(self):
        self.assertEqual(decode_response('{"category":"Suporte"}'), "Suporte")
        self.assertEqual(decode_response('{"abstain":true}'), ABSTAIN)
        self.assertEqual(decode_response('{"category":"suporte"}'), "out_of_domain")
        self.assertEqual(decode_response('{"category":"Suporte"}' + " " * 1024), "response_limit")
        for bad in ('{"category":"Suporte","category":"Outros"}', '{"abstain":false}',
                    '{"abstain":1}', '{"category":null}', '[]', '{"category":"Suporte"}{}',
                    '{"category":"Suporte","tool":"other"}', '\ud800', '{"x":NaN}'):
            self.assertEqual(decode_response(bad), "invalid_response", bad)

    def test_scoring_does_not_count_fallback_or_errors_as_model_success(self):
        cases = [{"id": str(i), "expected": x} for i, x in enumerate((*CATEGORIES, ABSTAIN))]
        predictions = {"0": ("Financeiro", 10), "1": (ABSTAIN, 20),
                       "2": ("invalid_response", 30), "3": ("Financeiro", 40)}
        score = evaluate(cases, predictions)
        self.assertEqual(score["determinate_accuracy"], 1 / 3)
        self.assertEqual(score["valid_contract_rate"], 3 / 4)
        self.assertEqual(score["expected_abstain_recall"], 0)
        self.assertAlmostEqual(score["macro_f1"], 2 / 9)
        self.assertEqual(score["latency_ms"]["p95"], 40)

    def test_predictions_require_exact_split_and_raw_responses(self):
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "predictions.jsonl"
            ids = {"one", "two"}
            valid = [{"id": "one", "response": '{"category":"Financeiro"}'},
                     {"id": "two", "failure": "timeout", "latency_ms": 7}]
            path.write_text("\n".join(map(json.dumps, valid)), encoding="utf-8")
            self.assertEqual(load_predictions(path, ids), {"one": ("Financeiro", None), "two": ("provider_failure", 7)})
            for items in (valid[:1], [valid[0], valid[0]],
                          [valid[0], {"id": "three", "failure": "timeout"}],
                          [valid[0], {"id": "two", "response": {"category": "Suporte"}}],
                          [valid[0], {"id": "two", "failure": "timeout", "latency_ms": True}],
                          [valid[0], {"id": "two", "failure": "timeout", "response": "{}"}]):
                path.write_text("\n".join(map(json.dumps, items)), encoding="utf-8")
                with self.assertRaises(ValueError):
                    load_predictions(path, ids)

    def test_synthetic_oracle_is_only_a_metric_self_check(self):
        cases, _ = load_corpus(ROOT / "corpus_v1.json")
        selected = [c for c in cases if c["split"] == "test"]
        # Expected labels are supplied directly here, not model predictions.
        report = evaluate(selected, {c["id"]: (c["expected"], None) for c in selected})
        self.assertEqual(report["valid_contract_rate"], 1)
        self.assertEqual(report["macro_f1"], 1)
        self.assertEqual(report["expected_abstain_recall"], 1)
        self.assertEqual(report["category_coverage"], 0.75)
        self.assertEqual(report["latency_ms"]["samples"], 0)


if __name__ == "__main__":
    unittest.main()
