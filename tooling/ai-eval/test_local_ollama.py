import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import Mock, patch

import local_ollama as local
from evaluate import ABSTAIN, CATEGORIES


def listing():
    return {"models": [{"name": local.MODEL, "model": local.MODEL,
                        "digest": "a" * 64, "size": 2_500_000_000,
                        "details": {"family": "qwen3", "quantization_level": "Q4_K_M"}}]}


def reply(raw='{"category":"Financeiro"}', **overrides):
    data = {"model": local.MODEL, "done": True, "done_reason": "stop",
            "message": {"role": "assistant", "content": raw},
            "eval_count": 8, "total_duration": 100000}
    data.update(overrides)
    return data


class LocalEvaluationTests(unittest.TestCase):
    def test_frozen_corpus_hash_and_request_has_no_labels_or_tools(self):
        cases = local.frozen_cases()
        self.assertEqual(len(cases), 144)
        req = local.make_request(cases[0]["text"])
        self.assertEqual(req["messages"][1], {"role": "user", "content": cases[0]["text"]})
        self.assertEqual(set(req), {"model", "messages", "format", "stream", "think", "keep_alive", "options"})
        self.assertFalse(req["stream"])
        self.assertFalse(req["think"])
        self.assertEqual(req["options"]["num_predict"], 64)
        self.assertEqual(req["format"]["anyOf"][0]["properties"]["category"]["enum"], list(CATEGORIES))
        self.assertEqual(len(local.contract_digest()), 64)

    def test_endpoint_is_literal_loopback_and_operations_are_fixed(self):
        fake = Mock()
        resp = fake.getresponse.return_value
        resp.status = 200
        resp.getheader.return_value = None
        resp.read.return_value = b'{"version":"0.99.0"}'
        with patch.object(local.http.client, "HTTPConnection", return_value=fake) as make:
            self.assertEqual(local.request("/api/version"), {"version": "0.99.0"})
            make.assert_called_once_with("127.0.0.1", 11434, timeout=85)
            self.assertEqual(fake.request.call_args.args, ("GET", "/api/version"))
            self.assertEqual(resp.read.call_args.args, (local.MAX_HTTP + 1,))
            for bad in ("https://other.invalid", "/api/pull", "/api/chat?model=remote"):
                with self.assertRaises(local.LocalError):
                    local.request(bad)
            self.assertEqual(make.call_count, 1)

    def test_protocol_rejects_redirects_oversize_and_duplicate_json(self):
        fake = Mock()
        resp = fake.getresponse.return_value
        resp.getheader.return_value = None
        with patch.object(local.http.client, "HTTPConnection", return_value=fake):
            resp.status = 302
            with self.assertRaisesRegex(local.LocalError, "http_status_302"):
                local.request("/api/tags")
            resp.status = 200
            for data in (b"x" * (local.MAX_HTTP + 1), b'{"x":1,"x":2}', b'[]'):
                resp.read.return_value = data
                with self.assertRaises(local.LocalError):
                    local.request("/api/tags")
            resp.getheader.return_value = str(local.MAX_HTTP + 1)
            with self.assertRaisesRegex(local.LocalError, "envelope_limit"):
                local.request("/api/version")
            self.assertEqual(fake.close.call_count, 5)

    def test_model_identity_denies_missing_cloud_or_wrong_quantization(self):
        self.assertEqual(local.selected_model(listing())["digest"], "a" * 64)
        for changes in ({"name": "qwen3:4b-instruct-cloud"}, {"remote_host": "example.invalid"},
                        {"size": 0}, {"digest": "invalid"},
                        {"details": {"family": "qwen3", "quantization_level": "Q8_0"}}):
            data = listing()
            data["models"][0].update(changes)
            with self.assertRaises(local.LocalError):
                local.selected_model(data)
        with self.assertRaises(local.LocalError):
            local.selected_model({"models": []})

    def test_chat_preserves_invalid_raw_reply_and_rejects_unexpected_channels(self):
        bad = '{"category":"outside-domain"}'
        with patch.object(local, "request", return_value=reply(bad)):
            self.assertEqual(local.chat("synthetic")["response"], bad)
        for change in ({"model": "wrong"}, {"done": False},
                       {"message": {"role": "assistant", "content": "x", "tool_calls": [{}]}},
                       {"message": {"role": "assistant", "content": "x", "thinking": "y"}},
                       {"message": {"role": "assistant", "content": "x" * (local.MAX_CAPTURE+1)}}):
            with patch.object(local, "request", return_value=reply(**change)):
                with self.assertRaises(local.LocalError):
                    local.chat("synthetic")
        with patch.object(local, "request", return_value=reply(done_reason="length")):
            self.assertTrue(local.chat("synthetic")["truncated"])

    def test_identity_records_full_digest_and_parameters(self):
        with patch.object(local, "request", side_effect=[{"version": "0.99.0"}, listing()]):
            value = local.identity()
        self.assertEqual(value["digest"], "a"*64)
        self.assertEqual(value["corpus_sha256"], local.CORPUS_SHA)
        self.assertEqual(value["parameters"], local.OPTIONS)

    def test_worker_timeout_stops_without_retry(self):
        with patch.object(local.subprocess, "run", side_effect=local.subprocess.TimeoutExpired("worker", 90)) as proc:
            with self.assertRaisesRegex(local.LocalError, "client_deadline"):
                local.invoke("warmup")
            proc.assert_called_once()
            self.assertIn("--confirm-offline-server", proc.call_args.args[0])

    def test_test_split_requires_matching_passing_development_report(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "dev.json"
            identity = {"digest": "a"}
            good = {"complete": True, "split": "dev", "identity": identity,
                    "gate_passed": True, "evaluation": {"cases": 24, "valid_contract_rate": 1,
                                                        "macro_f1": 0.8, "technical_failures": 0}}
            path.write_text(json.dumps(good))
            local.validate_dev_report(path, identity)
            with self.assertRaises(local.LocalError):
                local.validate_dev_report(path, {"digest": "b"})
            good["evaluation"]["macro_f1"] = 0.5
            path.write_text(json.dumps(good))
            with self.assertRaises(local.LocalError):
                local.validate_dev_report(path, identity)

    def test_full_mocked_development_records_raw_and_scores_no_real_model(self):
        cases = local.frozen_cases()
        labels = {case["id"]: case["expected"] for case in cases}
        fixed_identity = {"digest": "a"*64}
        residency = {"digest": "a"*64, "reported_bytes": 400, "reported_vram_bytes": 350}

        def fake(operation, timeout=90):
            if operation == "identity":
                return fixed_identity, 1
            if operation == "residency":
                return residency, 1
            label = labels.get(operation, "Financeiro")
            raw = json.dumps({"abstain": True} if label == ABSTAIN else {"category": label})
            return {"response": raw, "metrics": {"http_ms": 2, "eval_count": 5},
                    "truncated": False}, 3

        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "results"
            with patch.object(local, "invoke", side_effect=fake) as run, patch("builtins.print"):
                self.assertEqual(local.run("dev", out, None), 0)
            record = json.loads((out / "report.json").read_text())
            self.assertTrue(record["complete"])
            self.assertEqual(record["evaluation"]["cases"], 24)
            self.assertEqual(record["evaluation"]["macro_f1"], 1)
            self.assertEqual(record["timings"]["http_ms"]["samples"], 24)
            self.assertNotIn("text", record)
            operations = [call.args[0] for call in run.call_args_list]
            self.assertEqual(operations[:3], ["identity", "warmup", "residency"])
            self.assertEqual(operations[-1], "identity")
            self.assertEqual(len(operations), 28)

    def test_partial_failure_has_no_quality_claim_or_retry(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "results"
            with patch.object(local, "invoke", side_effect=[
                ({"digest": "a"}, 1), local.LocalError("client_deadline")
            ]) as fake, patch("builtins.print"):
                self.assertEqual(local.run("dev", out, None), 1)
                self.assertEqual(fake.call_count, 2)
            report = json.loads((out / "report.json").read_text())
            self.assertFalse(report["complete"])
            self.assertNotIn("evaluation", report)
            self.assertEqual(report["failures"], {"client_deadline": 1})

    def test_existing_result_directory_is_never_overwritten(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp)
            sentinel = path / "report.json"
            sentinel.write_text("preserve")
            with self.assertRaises(FileExistsError):
                local.run("dev", path, None)
            self.assertEqual(sentinel.read_text(), "preserve")


if __name__ == "__main__":
    unittest.main()
