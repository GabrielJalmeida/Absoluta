"""Offline tests; no network or real model calls."""
import contextlib
import copy
import io
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import Mock, patch

import remote_gemini as g
from evaluate import decode_response

KEY = "TEST-KEY-NEVER-REAL"


def envelope(raw='{"category":"Financeiro"}'):
    return {"candidates": [{"finishReason": "STOP", "content": {
        "role": "model", "parts": [{"text": raw}]}}],
        "modelVersion": g.DEFAULT_MODEL, "usageMetadata": {
            "promptTokenCount": 20, "candidatesTokenCount": 5, "totalTokenCount": 25}}


def result(case, version=g.DEFAULT_MODEL):
    raw = g.canonical({"abstain": True} if case["expected"] == "ABSTAIN"
                      else {"category": case["expected"]})
    return {"response": raw, "model_version": version, "tokens": {"totalTokenCount": 25},
            "http_ms": 1, "client_ms": 2}


class GeminiTests(unittest.TestCase):
    def setUp(self):
        self.env = patch.dict(os.environ, {g.KEY_ENV: KEY})
        self.env.start()
        self.addCleanup(self.env.stop)
        # All tests fail closed if a real socket were attempted.
        self.https = patch.object(g.http.client, "HTTPSConnection")
        self.connection = self.https.start()
        self.addCleanup(self.https.stop)

    def test_explicit_consent_required(self):
        with patch.object(g.sys, "argv", ["remote", "--max-calls", "4", "--output", "unused"]), \
                patch.object(g, "run") as run, contextlib.redirect_stderr(io.StringIO()):
            with self.assertRaises(SystemExit):
                g.main()
            run.assert_not_called()
        self.connection.assert_not_called()

    def test_missing_key_and_invalid_model_fail_before_network(self):
        with patch.dict(os.environ, {g.KEY_ENV: ""}):
            with self.assertRaisesRegex(g.RemoteError, "missing_or_invalid"):
                g.request(g.DEFAULT_MODEL, "synthetic")
        with self.assertRaisesRegex(g.RemoteError, "model_not_allowlisted"):
            g.request("https://evil.invalid", "synthetic")
        self.connection.assert_not_called()

    def test_fixed_https_request_no_key_in_url_or_body(self):
        conn = self.connection.return_value
        response = conn.getresponse.return_value
        response.status = 200
        response.getheader.return_value = None
        response.read.return_value = g.canonical(envelope()).encode()
        self.assertEqual(g.request(g.DEFAULT_MODEL, "mensagem ficticia"), envelope())
        args, kwargs = conn.request.call_args
        self.assertEqual(self.connection.call_args.args, (g.HOST, 443))
        self.assertTrue(self.connection.call_args.kwargs["context"].check_hostname)
        self.assertEqual(args, ("POST", "/v1beta/models/" + g.DEFAULT_MODEL + ":generateContent"))
        self.assertEqual(kwargs["headers"]["x-goog-api-key"], KEY)
        self.assertNotIn(KEY.encode(), kwargs["body"])
        self.assertNotIn(KEY, args[1])
        payload = json.loads(kwargs["body"])
        self.assertEqual(set(payload), {"systemInstruction", "contents", "generationConfig"})
        self.assertEqual(payload["contents"], [{"role": "user", "parts": [{"text": "mensagem ficticia"}]}])
        self.assertEqual(payload["generationConfig"]["maxOutputTokens"], 128)
        conn.close.assert_called_once()

    def test_redirect_rate_limit_and_invalid_envelope_not_retried(self):
        conn = self.connection.return_value
        response = conn.getresponse.return_value
        for status in (302, 429, 500):
            response.status = status
            with self.assertRaisesRegex(g.RemoteError, f"http_status_{status}"):
                g.request(g.DEFAULT_MODEL, "synthetic")
        self.assertEqual(conn.request.call_count, 3)
        response.status = 200
        response.getheader.return_value = str(g.MAX_HTTP + 1)
        with self.assertRaisesRegex(g.RemoteError, "envelope_limit"):
            g.request(g.DEFAULT_MODEL, "synthetic")
        response.getheader.return_value = None
        response.read.return_value = b'{"x":1,"x":2}'
        with self.assertRaises(g.RemoteError):
            g.request(g.DEFAULT_MODEL, "synthetic")

    def test_raw_response_preserved_even_if_semantically_invalid(self):
        for raw in ('{"abstain":false}', '{"category":"unexpected"}', 'not json'):
            response = g.decode_envelope(envelope(raw))
            self.assertEqual(response["response"], raw)
            self.assertNotIn(decode_response(raw), ("ABSTAIN", "Financeiro", "Suporte", "Outros"))
        obj = envelope()
        obj["candidates"][0]["content"]["parts"] = [
            {"text": '{"category":', "thoughtSignature": "ignored"}, {"text": '"Financeiro"}'}]
        self.assertEqual(g.decode_envelope(obj)["response"], '{"category":"Financeiro"}')

    def test_rejects_other_channels_and_incomplete_provider_result(self):
        obj = envelope()
        candidate = obj["candidates"][0]
        for bad in ({"functionCall": {"name": "x"}}, {"text": "x", "thought": True},
                    {"text": "x", "thought": 0}, {"text": "x" * (g.MAX_CAPTURE + 1)}):
            edited = copy.deepcopy(obj)
            edited["candidates"][0]["content"]["parts"] = [bad]
            with self.assertRaises(g.RemoteError):
                g.decode_envelope(edited)
        for key in ("groundingMetadata", "urlContextMetadata"):
            candidate[key] = {"x": True}
            with self.assertRaises(g.RemoteError):
                g.decode_envelope(obj)
            del candidate[key]
        candidate["finishReason"] = "MAX_TOKENS"
        with self.assertRaises(g.RemoteError):
            g.decode_envelope(obj)
        obj = envelope()
        del obj["usageMetadata"]
        with self.assertRaises(g.RemoteError):
            g.decode_envelope(obj)

    def test_frozen_development_and_smoke_selection(self):
        smoke, dev = g.dev_cases(4), g.dev_cases(24)
        self.assertEqual(len(smoke), 4)
        self.assertEqual(len(dev), 24)
        self.assertEqual(len({c["expected"] for c in smoke}), 4)
        self.assertTrue(all(c["split"] == "dev" for c in dev))
        outsider = next(c for c in g.frozen_cases() if c["split"] == "test")
        with patch.object(g, "request") as request, contextlib.redirect_stdout(io.StringIO()) as out:
            g.worker(g.DEFAULT_MODEL, outsider["id"], 24)
            request.assert_not_called()
            self.assertEqual(json.loads(out.getvalue())["kind"], "case_not_authorized")

    def test_deadline_does_not_retry_or_pass_secret_in_argv(self):
        with patch.object(g.subprocess, "run", side_effect=subprocess.TimeoutExpired("worker", 45)) as run:
            with self.assertRaisesRegex(g.RemoteError, "client_deadline"):
                g.invoke(g.DEFAULT_MODEL, g.dev_cases(4)[0]["id"], 4)
            run.assert_called_once()
            self.assertNotIn(KEY, str(run.call_args.args))
            self.assertEqual(run.call_args.kwargs["timeout"], g.TIMEOUT)

    def run_mock(self, n, side_effect=None):
        cases = {c["id"]: c for c in g.dev_cases(n)}
        with tempfile.TemporaryDirectory() as tmp:
            output = Path(tmp) / "run"
            with patch.object(g, "invoke", side_effect=side_effect or
                              (lambda model, cid, budget: result(cases[cid]))) as invoke, \
                    contextlib.redirect_stdout(io.StringIO()):
                rc = g.run(g.DEFAULT_MODEL, n, output)
                report = json.loads((output / "report.json").read_text())
                count = invoke.call_count
            self.assertNotIn(KEY, g.canonical(report))
        return rc, report, count

    def test_smoke_is_not_a_quality_gate(self):
        rc, report, count = self.run_mock(4)
        self.assertEqual((rc, count), (0, 4))
        self.assertTrue(report["complete"])
        self.assertFalse(report["gate_passed"])
        self.assertEqual(report["tokens_observed"]["totalTokenCount"], 100)

    def test_full_development_mock_passes_gate(self):
        rc, report, count = self.run_mock(24)
        self.assertEqual((rc, count), (0, 24))
        self.assertTrue(report["complete"])
        self.assertTrue(report["gate_passed"])

    def test_partial_failure_has_no_quality_claim_or_retry(self):
        first = result(g.dev_cases(4)[0])
        rc, report, count = self.run_mock(4, [first, g.RemoteError("http_status_429")])
        self.assertEqual((rc, count), (1, 2))
        self.assertFalse(report["complete"])
        self.assertFalse(report["gate_passed"])
        self.assertNotIn("evaluation", report)
        self.assertEqual(report["observed"], 1)
        self.assertEqual(report["failures"], {"http_status_429": 1})

    def test_model_version_change_stops(self):
        cases = g.dev_cases(4)
        rc, report, count = self.run_mock(4, [result(cases[0]), result(cases[1], "new-version")])
        self.assertEqual((rc, count), (1, 2))
        self.assertFalse(report["complete"])
        self.assertEqual(report["failures"], {"model_version_changed": 1})

    def test_existing_output_not_overwritten(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp)
            marker = path / "report.json"
            marker.write_text("original")
            with patch.object(g, "invoke") as invoke:
                with self.assertRaises(FileExistsError):
                    g.run(g.DEFAULT_MODEL, 4, path)
                invoke.assert_not_called()
            self.assertEqual(marker.read_text(), "original")


if __name__ == "__main__":
    unittest.main()
