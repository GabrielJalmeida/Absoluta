"""F5.4b: isolated Gemini adapter PoC, synthetic development cases only.

The Rust interpreter is unchanged. Explicit external-send consent and a
session API key are required. No test split, tools, retries or custom URL.
"""
from __future__ import annotations

import argparse
from collections import Counter
import hashlib
import http.client
import json
import os
from pathlib import Path
import re
import ssl
import subprocess
import sys
import time

from evaluate import MAX_FILE, evaluate, load_predictions, strict_json
from local_ollama import CORPUS_SHA, SYSTEM, LocalError, canonical, frozen_cases, passes_gate, summarize

HOST = "generativelanguage.googleapis.com"
PORT = 443
MODELS = ("gemini-3.1-flash-lite", "gemini-3.5-flash-lite")
DEFAULT_MODEL = MODELS[0]
KEY_ENV = "GEMINI_API_KEY"
MAX_HTTP = 256 * 1024
MAX_CAPTURE = 8192
MAX_REQUEST = 16 * 1024
TIMEOUT = 45
# A Boolean false is rejected by the common strict decoder. The Gemini
# schema subset documents enums for strings/numbers, not boolean enums.
SCHEMA = {
    "anyOf": [
        {"type": "object", "properties": {
            "category": {"type": "string", "enum": ["Financeiro", "Suporte", "Outros"]}},
         "required": ["category"], "additionalProperties": False},
        {"type": "object", "properties": {"abstain": {"type": "boolean"}},
         "required": ["abstain"], "additionalProperties": False},
    ],
}
GENERATION = {"temperature": 0, "candidateCount": 1, "maxOutputTokens": 128,
              "thinkingConfig": {"thinkingLevel": "MINIMAL", "includeThoughts": False},
              "responseMimeType": "application/json", "responseJsonSchema": SCHEMA}


class RemoteError(Exception):
    """Only fixed diagnostic codes, not raw bodies, keys or provider errors."""


def key_from_env():
    key = os.environ.get(KEY_ENV, "")
    if not key or len(key) > 1024 or any(not 33 <= ord(ch) <= 126 for ch in key):
        raise RemoteError("missing_or_invalid_gemini_key")
    return key


def check_model(model):
    if model not in MODELS:
        raise RemoteError("model_not_allowlisted")


def dev_cases(max_calls):
    if type(max_calls) is not int or max_calls not in (4, 24):
        raise RemoteError("invalid_call_budget")
    try:
        dev = [case for case in frozen_cases() if case["split"] == "dev"]
    except LocalError as exc:
        raise RemoteError("corpus_digest_mismatch") from exc
    if max_calls == 24:
        return dev
    # Fixed first example of each label, no cherry-picking by model result.
    chosen = {}
    for case in dev:
        chosen.setdefault(case["expected"], case)
    if len(chosen) != 4:
        raise RemoteError("unexpected_dev_balance")
    return list(chosen.values())


def make_request(text):
    return {"systemInstruction": {"parts": [{"text": SYSTEM}]},
            "contents": [{"role": "user", "parts": [{"text": text}]}],
            "generationConfig": GENERATION}


def protocol_digest(model):
    check_model(model)
    return hashlib.sha256(canonical({"version": 1, "provider": "gemini", "model": model,
                                    "host": HOST, "system": SYSTEM,
                                    "generation": GENERATION}).encode("ascii")).hexdigest()


def request(model, text):
    check_model(model)
    key = key_from_env()
    payload = canonical(make_request(text)).encode("ascii")
    if len(payload) > MAX_REQUEST:
        raise RemoteError("request_limit")
    # Literal HTTPS origin, default CA and hostname validation, no proxy,
    # redirects, fallback provider, or secret in URL/argv.
    conn = http.client.HTTPSConnection(HOST, PORT, timeout=30,
                                       context=ssl.create_default_context())
    try:
        path = "/v1beta/models/" + model + ":generateContent"
        conn.request("POST", path, body=payload,
                     headers={"Content-Type": "application/json", "Accept": "application/json",
                              "x-goog-api-key": key, "Connection": "close"})
        response = conn.getresponse()
        if response.status != 200:
            # In particular no retry on 429, 5xx or uncertain transport.
            raise RemoteError("http_status_" + str(response.status))
        length = response.getheader("Content-Length")
        if length is not None and (not length.isascii() or not length.isdecimal()
                                   or int(length) > MAX_HTTP):
            raise RemoteError("envelope_limit")
        data = response.read(MAX_HTTP + 1)
        if len(data) > MAX_HTTP:
            raise RemoteError("envelope_limit")
        obj = strict_json(data.decode("utf-8"))
        if not isinstance(obj, dict) or "error" in obj:
            raise RemoteError("invalid_envelope")
        return obj
    except TimeoutError as exc:
        raise RemoteError("transport_timeout") from exc
    except (OSError, http.client.HTTPException, ValueError, UnicodeError, RecursionError) as exc:
        raise RemoteError("transport_or_envelope_failure") from exc
    finally:
        conn.close()


def decode_envelope(obj):
    feedback = obj.get("promptFeedback")
    if feedback is not None:
        if not isinstance(feedback, dict):
            raise RemoteError("invalid_prompt_feedback")
        if feedback.get("blockReason") not in (None, "BLOCK_REASON_UNSPECIFIED"):
            raise RemoteError("prompt_blocked")
    candidates = obj.get("candidates")
    if (not isinstance(candidates, list) or len(candidates) != 1
            or not isinstance(candidates[0], dict)):
        raise RemoteError("unexpected_candidate_count")
    candidate = candidates[0]
    if candidate.get("finishReason") != "STOP":
        raise RemoteError("generation_incomplete_or_blocked")
    if candidate.get("groundingMetadata") or candidate.get("urlContextMetadata"):
        raise RemoteError("unexpected_external_context")
    content = candidate.get("content")
    if not isinstance(content, dict) or content.get("role") != "model":
        raise RemoteError("invalid_content")
    parts = content.get("parts")
    if not isinstance(parts, list) or not 1 <= len(parts) <= 32:
        raise RemoteError("invalid_parts")
    result = []
    count = 0
    for part in parts:
        if (not isinstance(part, dict) or not set(part) <= {"text", "thought", "thoughtSignature"}
                or not isinstance(part.get("text"), str)
                or ("thought" in part and part["thought"] is not False)):
            raise RemoteError("unexpected_message_channel")
        text = part["text"]
        try:
            count += len(text.encode("utf-8"))
        except UnicodeError as exc:
            raise RemoteError("invalid_response_text") from exc
        if count > MAX_CAPTURE:
            raise RemoteError("response_capture_limit")
        result.append(text)
    version = obj.get("modelVersion")
    if not isinstance(version, str) or re.fullmatch(r"[0-9A-Za-z_.-]{1,128}", version) is None:
        raise RemoteError("missing_model_version")
    usage = obj.get("usageMetadata")
    if not isinstance(usage, dict):
        raise RemoteError("missing_usage_metadata")
    metrics = {}
    for key in ("promptTokenCount", "candidatesTokenCount", "thoughtsTokenCount",
                "totalTokenCount", "cachedContentTokenCount"):
        if key in usage:
            value = usage[key]
            if type(value) is not int or not 0 <= value <= 1_000_000:
                raise RemoteError("invalid_usage_metadata")
            metrics[key] = value
    if not {"promptTokenCount", "totalTokenCount"} <= metrics.keys():
        raise RemoteError("missing_usage_metadata")
    return {"response": "".join(result), "model_version": version, "tokens": metrics}


def worker(model, case_id, max_calls):
    try:
        check_model(model)
        matches = [case for case in dev_cases(max_calls) if case["id"] == case_id]
        if len(matches) != 1:
            raise RemoteError("case_not_authorized")
        start = time.perf_counter()
        answer = decode_envelope(request(model, matches[0]["text"]))
        answer["http_ms"] = round((time.perf_counter() - start) * 1000, 3)
        print(canonical({"ok": True, "value": answer}))
    except (RemoteError, OSError, ValueError, UnicodeError, RecursionError) as exc:
        code = str(exc) if isinstance(exc, RemoteError) else "invalid_local_data"
        print(canonical({"ok": False, "kind": code}))
    return 0


def invoke(model, case_id, max_calls):
    start = time.perf_counter()
    try:
        # Key inherited in process environment; no command-line secret.
        result = subprocess.run([sys.executable, "-B", str(Path(__file__).resolve()),
                                 "--allow-remote", "--model", model, "--max-calls",
                                 str(max_calls), "--_worker", case_id],
                                capture_output=True, timeout=TIMEOUT, check=False)
    except subprocess.TimeoutExpired as exc:
        raise RemoteError("client_deadline") from exc
    except OSError as exc:
        raise RemoteError("worker_unavailable") from exc
    if result.returncode or len(result.stdout) > MAX_HTTP:
        raise RemoteError("worker_failure")
    try:
        envelope = strict_json(result.stdout.decode("utf-8"))
    except (ValueError, UnicodeError, RecursionError) as exc:
        raise RemoteError("worker_invalid") from exc
    if not isinstance(envelope, dict):
        raise RemoteError("worker_invalid")
    if envelope.get("ok") is not True:
        kind = envelope.get("kind")
        if not isinstance(kind, str) or re.fullmatch(r"[a-z0-9_]{1,80}", kind) is None:
            kind = "worker_failure"
        raise RemoteError(kind)
    value = envelope.get("value")
    if not isinstance(value, dict):
        raise RemoteError("worker_invalid")
    value["client_ms"] = round((time.perf_counter() - start) * 1000, 3)
    return value


def run(model, max_calls, output):
    check_model(model)
    cases = dev_cases(max_calls)
    key_from_env()  # No worker or output created if credential is absent.
    output.mkdir(parents=True, exist_ok=False)
    report = {"complete": False, "provider": "gemini", "model": model,
              "split": "dev" if max_calls == 24 else "dev-smoke",
              "corpus_sha256": CORPUS_SHA, "protocol_sha256": protocol_digest(model),
              "generation": GENERATION, "model_version": None,
              "max_calls": max_calls, "attempted": 0, "observed": 0,
              "gate_passed": False, "failures": {}, "tokens_observed": {},
              "token_metadata_samples": 0, "timings": {}}
    predictions = output / "predictions.jsonl"
    timings = []
    tokens = Counter()
    errors = Counter()
    try:
        with predictions.open("x", encoding="utf-8", newline="\n") as stream:
            written = 0
            for case in cases:
                report["attempted"] += 1
                result = invoke(model, case["id"], max_calls)
                tokens.update(result["tokens"])
                report["token_metadata_samples"] += 1
                timings.append({"http_ms": result["http_ms"], "client_ms": result["client_ms"]})
                if report["model_version"] is None:
                    report["model_version"] = result["model_version"]
                elif report["model_version"] != result["model_version"]:
                    raise RemoteError("model_version_changed")
                entry = canonical({"id": case["id"], "response": result["response"],
                                   "latency_ms": result["http_ms"]}) + "\n"
                written += len(entry.encode("ascii"))
                if written > MAX_FILE:
                    raise RemoteError("prediction_file_limit")
                stream.write(entry)
                stream.flush()
                report["observed"] += 1
                print(f"{report['split']}: {report['observed']}/{max_calls}", flush=True)
        predictions_data = load_predictions(predictions, {case["id"] for case in cases})
        report["evaluation"] = evaluate(cases, predictions_data)
        report["complete"] = True
        # Four-case smoke is diagnostic only; never a gate or test split.
        report["gate_passed"] = max_calls == 24 and passes_gate(report["evaluation"])
    except KeyboardInterrupt:
        errors["cancelled"] += 1
    except (RemoteError, OSError, ValueError, UnicodeError, RecursionError, KeyError, TypeError) as exc:
        errors[str(exc) if isinstance(exc, RemoteError) else "invalid_or_unavailable_input"] += 1
    finally:
        report["failures"] = dict(errors)
        report["tokens_observed"] = dict(tokens)
        report["timings"] = summarize(timings)
        (output / "report.json").write_text(json.dumps(report, ensure_ascii=True, indent=2),
                                           encoding="utf-8")
    print("Complete." if report["complete"] else "Incomplete; no automatic retry.")
    print("Report:", output / "report.json")
    # A smoke complete but semantically inaccurate run is still diagnostic;
    # no quality gate is claimed. In full dev gate failure is nonzero.
    return 0 if report["complete"] and (max_calls == 4 or report["gate_passed"]) else 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--allow-remote", action="store_true",
                        help="authorize external synthetic requests and possible quota/cost")
    parser.add_argument("--model", choices=MODELS, default=DEFAULT_MODEL)
    parser.add_argument("--max-calls", type=int, choices=(4, 24), required=True)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--_worker", help=argparse.SUPPRESS)
    args = parser.parse_args()
    if not args.allow_remote:
        parser.error("explicit --allow-remote authorization required")
    if args._worker is not None:
        return worker(args.model, args._worker, args.max_calls)
    if args.output is None:
        parser.error("new --output directory required")
    try:
        return run(args.model, args.max_calls, args.output)
    except RemoteError as exc:
        print("Error:", str(exc), file=sys.stderr)
    except (OSError, ValueError, UnicodeError):
        print("Error: invalid or existing destination/input", file=sys.stderr)
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
