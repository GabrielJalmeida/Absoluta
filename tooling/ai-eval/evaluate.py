"""Offline scoring for classify@1. Never contacts a model or records real data.

Prediction JSONL: {"id":"fin-07","response":"{\"category\":\"Financeiro\"}"}
or {"id":"fin-07","failure":"timeout"}. Optional latency_ms is measured
by the caller. Responses must be raw strings, not parsed/repaired objects.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import math
import statistics
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent
MAX_FILE = 2 * 1024 * 1024
MAX_RESPONSE = 1024
CATEGORIES = ("Financeiro", "Suporte", "Outros")
ABSTAIN = "ABSTAIN"
FAILURES = {"timeout", "unavailable", "cancelled", "denied"}
EXPECTED = {*CATEGORIES, ABSTAIN}


def strict_json(text):
    def unique(items):
        result = {}
        for key, value in items:
            if key in result:
                raise ValueError("duplicate key")
            result[key] = value
        return result

    def invalid_constant(_):
        raise ValueError("non-finite JSON value")

    return json.loads(text, object_pairs_hook=unique, parse_constant=invalid_constant)


def bounded_read(path: Path) -> bytes:
    with path.open("rb") as file:
        data = file.read(MAX_FILE + 1)
    if len(data) > MAX_FILE:
        raise ValueError("file byte limit exceeded")
    return data


def load_corpus(path: Path):
    raw = bounded_read(path)
    data = strict_json(raw.decode("utf-8"))
    if not isinstance(data, dict) or type(data.get("corpus_version")) is not int \
            or data["corpus_version"] != 1 or data.get("intent") != "classify@1" \
            or data.get("categories") != list(CATEGORIES) or data.get("abstention_label") != ABSTAIN:
        raise ValueError("unsupported corpus contract")
    cases = data.get("cases")
    if not isinstance(cases, list) or len(cases) != 144:
        raise ValueError("unexpected frozen corpus size")
    ids, texts, counts = set(), set(), Counter()
    for case in cases:
        if not isinstance(case, dict) or not all(isinstance(case.get(k), str) for k in
                                                  ("id", "text", "split", "expected")):
            raise ValueError("invalid corpus case")
        cid, text, split, expected = (case[k] for k in ("id", "text", "split", "expected"))
        if not cid or cid in ids or not text.strip() or len(text.encode("utf-8")) > 8192 \
                or text in texts or split not in ("dev", "test") or expected not in EXPECTED:
            raise ValueError("invalid or duplicate corpus case")
        ids.add(cid)
        texts.add(text)
        counts[split, expected] += 1
    if any(counts[split, label] != count
           for split, count in (("dev", 6), ("test", 30)) for label in EXPECTED):
        raise ValueError("unexpected frozen split balance")
    return cases, hashlib.sha256(raw.replace(b"\r\n", b"\n")).hexdigest()


def decode_response(text: str):
    """Equivalent classification domain check, never repairs JSON."""
    try:
        if len(text.encode("utf-8")) > MAX_RESPONSE:
            return "response_limit"
        obj = strict_json(text)
    except (ValueError, UnicodeError, RecursionError):
        return "invalid_response"
    if not isinstance(obj, dict) or len(obj) != 1:
        return "invalid_response"
    if "category" in obj and isinstance(obj["category"], str):
        try:
            obj["category"].encode("utf-8")
        except UnicodeError:
            return "invalid_response"
        return obj["category"] if obj["category"] in CATEGORIES else "out_of_domain"
    if obj.get("abstain") is True:
        return ABSTAIN
    return "invalid_response"


def load_predictions(path: Path, ids: set[str]):
    result = {}
    raw = bounded_read(path)
    lines = raw.decode("utf-8").split("\n")
    if lines[-1] == "":
        lines.pop()
    for line in lines:
        if not line.strip():
            raise ValueError("blank prediction line")
        try:
            item = strict_json(line)
        except (ValueError, RecursionError) as error:
            raise ValueError("malformed prediction record") from error
        if not isinstance(item, dict) or not set(item) <= {"id", "response", "failure", "latency_ms"}:
            raise ValueError("invalid prediction record")
        cid = item.get("id")
        if not isinstance(cid, str) or cid not in ids or cid in result:
            raise ValueError("unknown or duplicate prediction ID")
        if ("response" in item) == ("failure" in item):
            raise ValueError("prediction needs exactly one outcome")
        if "response" in item:
            if not isinstance(item["response"], str):
                raise ValueError("response must be raw JSON text")
            prediction = decode_response(item["response"])
        else:
            if not isinstance(item["failure"], str) or item["failure"] not in FAILURES:
                raise ValueError("invalid provider failure")
            prediction = "provider_failure"
        latency = item.get("latency_ms")
        if "latency_ms" in item and (
            type(latency) not in (int, float) or not 0 <= latency <= 86_400_000
        ):
            raise ValueError("invalid latency")
        result[cid] = (prediction, latency)
    if result.keys() != ids:
        raise ValueError("prediction IDs do not exactly cover the split")
    return result


def evaluate(cases, predictions):
    """Abstention and invalid replies are not counted as correct categories."""
    confusion = {actual: Counter() for actual in (*CATEGORIES, ABSTAIN)}
    outcomes = Counter()
    latency = []
    for case in cases:
        predicted, elapsed = predictions[case["id"]]
        confusion[case["expected"]][predicted] += 1
        outcomes[predicted] += 1
        if elapsed is not None:
            latency.append(elapsed)

    def divide(n, d):
        return n / d if d else 0.0

    per_class = {}
    for label in CATEGORIES:
        tp = confusion[label][label]
        fp = sum(confusion[actual][label] for actual in EXPECTED if actual != label)
        fn = sum(confusion[label].values()) - tp
        per_class[label] = {
            "precision": divide(tp, tp + fp),
            "recall": divide(tp, tp + fn),
            "f1": divide(2 * tp, 2 * tp + fp + fn),
            "support": tp + fn,
        }
    total = len(cases)
    classified = sum(outcomes[category] for category in CATEGORIES)
    determinate = sum(sum(confusion[category].values()) for category in CATEGORIES)
    abstain_cases = sum(confusion[ABSTAIN].values())
    valid = classified + outcomes[ABSTAIN]
    sorted_latency = sorted(latency)
    return {
        "cases": total,
        "valid_contract_rate": divide(valid, total),
        "category_coverage": divide(classified, total),
        "determinate_accuracy": divide(sum(confusion[c][c] for c in CATEGORIES), determinate),
        "macro_f1": statistics.mean(item["f1"] for item in per_class.values()),
        "expected_abstain_recall": divide(confusion[ABSTAIN][ABSTAIN], abstain_cases),
        "abstentions": outcomes[ABSTAIN],
        "technical_failures": outcomes["provider_failure"],
        "invalid_replies": sum(outcomes[k] for k in ("response_limit", "invalid_response", "out_of_domain")),
        "per_class": per_class,
        "confusion": {key: dict(sorted(row.items())) for key, row in confusion.items()},
        "latency_ms": {
            "samples": len(sorted_latency),
            "p50": statistics.median(sorted_latency) if sorted_latency else None,
            "p95": sorted_latency[math.ceil(0.95 * len(sorted_latency)) - 1] if sorted_latency else None,
        },
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--corpus", type=Path, default=ROOT / "corpus_v1.json")
    parser.add_argument("--split", choices=("dev", "test"), default="test")
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--verify-corpus", action="store_true")
    mode.add_argument("--predictions", type=Path)
    args = parser.parse_args()
    try:
        cases, digest = load_corpus(args.corpus)
        if args.verify_corpus:
            report = {"corpus_sha256": digest, "total": len(cases),
                      "dev": 24, "test": 120, "model_evaluated": False}
        else:
            selected = [case for case in cases if case["split"] == args.split]
            predictions = load_predictions(args.predictions, {case["id"] for case in selected})
            report = {"corpus_sha256": digest, "split": args.split, "intent": "classify@1",
                      "evaluation": evaluate(selected, predictions)}
        print(json.dumps(report, ensure_ascii=False, indent=2, allow_nan=False))
        return 0
    except (ValueError, OSError, UnicodeError, RecursionError):
        # Never echo paths, request text, raw replies or model exceptions.
        print("error: invalid or unavailable evaluation input", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
