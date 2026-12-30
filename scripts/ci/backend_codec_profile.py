"""E4.3b-v1: bounded synthetic codec timing and interruption evidence."""
import argparse
import collections
import datetime
import json
import os
import pathlib
import platform
import subprocess
import time

from backend_control_profile import command, digest, json_write, quantiles, rss_reader

RUNS = 5
WARMUPS = 3
SAMPLES = 31
BATCH = 16
TIMEOUT = 30
RSS_INTERVAL = 0.005
DELAY_NS = 2_000_000
GUARD_NS = 5_000_000_000
MAX_CALLS = 2_000_000
SHAPES = {
    "decode_int": (4, 8),
    "encode_int": (8, 2),
    "decode_escaped": (65_536, 10_922),
    "encode_escaped": (43_690, 262_142),
}
KINDS = ("latency", "cancel", "deadline")


def natural(value):
    return type(value) is int and value >= 0


def classify(row):
    """Only claim in-call observation when the whole signal bracket fits."""
    start, end = row["call_start_ns"], row["call_end_ns"]
    before, after = row["signal_before_ns"], row["signal_after_ns"]
    if start < before and after < end:
        return "during_call"
    if after < start:
        return "before_call"
    return "boundary_or_clock_tie"


def validate(rows, workload):
    """Gate completeness, protocol and correctness, not observed latency."""
    if workload not in SHAPES or not all(
        isinstance(row, dict) and row.get("workload") == workload for row in rows
    ):
        return "invalid workload or row"
    protocols = [row for row in rows if row.get("kind") == "protocol"]
    if len(protocols) != 1:
        return "missing or duplicate protocol"
    input_bytes, output_bytes = SHAPES[workload]
    fields = {
        "version": "E4.3b-v1", "warmups": WARMUPS, "samples": SAMPLES,
        "batch": BATCH, "delay_ns": DELAY_NS, "guard_ns": GUARD_NS,
        "max_calls": MAX_CALLS, "input_bytes": input_bytes, "output_bytes": output_bytes,
    }
    if any(type(protocols[0].get(k)) is not type(v) or protocols[0][k] != v
           for k, v in fields.items()):
        return "protocol mismatch"
    seen = set()
    for row in rows:
        kind = row.get("kind")
        if kind == "protocol":
            continue
        index = row.get("sample")
        if kind not in KINDS or not natural(index) or index >= WARMUPS + SAMPLES:
            return "unknown kind or sample"
        if row.get("warmup") is not (index < WARMUPS) or (kind, index) in seen:
            return "incorrect warmup or duplicate sample"
        seen.add((kind, index))
        if kind == "latency":
            values = row.get("latency_ns")
            if not isinstance(values, list) or len(values) != BATCH or not all(
                natural(value) for value in values
            ):
                return "invalid latency batch"
            continue
        keys = ("call_start_ns", "call_end_ns", "signal_before_ns",
                "signal_after_ns", "completed_calls")
        if not all(natural(row.get(k)) for k in keys):
            return "invalid interruption counter"
        start, end, before, after, completed = (row[k] for k in keys)
        if start > end or before > after or end < before or completed >= MAX_CALLS:
            return "inconsistent interruption chronology"
        if kind == "cancel" and row.get("exit") != "Cancelled":
            return "incorrect cancellation exit"
        if kind == "deadline" and (
            row.get("exit") != "DeadlineExceeded" or before != DELAY_NS or before != after
        ):
            return "incorrect deadline exit or signal"
    expected = {(kind, i) for kind in KINDS for i in range(WARMUPS + SAMPLES)}
    return None if seen == expected else "incomplete samples"


def summarize(rows):
    measured = [row for row in rows if row.get("warmup") is False]
    result = {"codec_latency": quantiles(
        [n for row in measured if row["kind"] == "latency" for n in row["latency_ns"]]
    )}
    for kind in ("cancel", "deadline"):
        attempts = [row for row in measured if row["kind"] == kind]
        active = [row for row in attempts if classify(row) == "during_call"]
        result[kind] = {
            "attempts": len(attempts),
            "classifications": dict(collections.Counter(classify(row) for row in attempts)),
            "completed_calls": [row["completed_calls"] for row in attempts],
            "active_lag_lower_ns": quantiles([
                max(0, row["call_end_ns"] - row["signal_after_ns"]) for row in active
            ]),
            "active_lag_upper_ns": quantiles([
                row["call_end_ns"] - row["signal_before_ns"] for row in active
            ]),
        }
    return result


def run_one(binary, output, workload, number):
    stem = f"run_{number:02d}"
    stdout = output / (stem + ".jsonl")
    stderr = output / (stem + ".stderr.txt")
    samples = []
    started = time.monotonic_ns()
    timeout = False
    with stdout.open("wb") as out, stderr.open("wb") as err:
        process = subprocess.Popen([str(binary), workload], stdout=out, stderr=err)
        try:
            sample, close = rss_reader(process.pid)
        except (OSError, AttributeError):
            sample, close = lambda: None, lambda: None
        try:
            while process.poll() is None:
                elapsed = time.monotonic_ns() - started
                reading = sample()
                if reading is not None:
                    rss, peak = reading
                    samples.append({"elapsed_ns": elapsed, "rss_bytes": rss,
                                    "reported_peak_bytes": peak})
                if elapsed >= TIMEOUT * 1_000_000_000:
                    timeout = True
                    process.kill()
                    break
                time.sleep(RSS_INTERVAL)
        finally:
            close()
            if process.poll() is None:
                process.kill()
            process.wait()
    (output / (stem + ".rss.jsonl")).write_text(
        "".join(json.dumps(r) + "\n" for r in samples), encoding="utf-8")
    rows = []
    parse_errors = 0
    for line in stdout.read_text(encoding="utf-8", errors="replace").splitlines():
        try:
            rows.append(json.loads(line))
        except ValueError:
            parse_errors += 1
    validation_error = validate(rows, workload)
    valid = process.returncode == 0 and not timeout and not parse_errors and validation_error is None
    info = {
        "run": number, "exit_code": process.returncode, "timed_out": timeout,
        "elapsed_ns": time.monotonic_ns() - started,
        "parse_errors": parse_errors, "validation_error": validation_error,
        "valid": valid, "raw_rows": len(rows), "rss_samples": len(samples),
        "sampled_peak_bytes": max((r["reported_peak_bytes"] for r in samples), default=None),
        "summary": summarize(rows) if valid else None,
    }
    json_write(output / (stem + ".summary.json"), info)
    return info, rows


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=pathlib.Path, required=True)
    parser.add_argument("--binary", type=pathlib.Path, default=pathlib.Path(
        "target/release/examples/backend_codec_profile" + (".exe" if os.name == "nt" else "")))
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    root = args.output.resolve()
    root.mkdir(parents=True, exist_ok=True)
    json_write(root / "metadata.json", {
        "protocol": "E4.3b-v1", "git_sha": command("git", "rev-parse", "HEAD"),
        "timestamp_utc": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "build": "release, default features, locked",
        "cargo_lock_sha256": digest(pathlib.Path("Cargo.lock")),
        "fixture_source_sha256": digest(pathlib.Path(
            "crates/absoluta-core/examples/backend_codec_profile.rs")),
        "collector_sha256": digest(pathlib.Path(__file__).resolve()),
        "shared_helpers_sha256": digest(pathlib.Path(__file__).with_name("backend_control_profile.py")),
        "binary_sha256": digest(binary), "rustc": command("rustc", "-Vv"),
        "cargo": command("cargo", "-V"), "platform": platform.platform(),
        "processor": platform.processor(), "machine": platform.machine(),
        "logical_cpu_count": os.cpu_count(), "runner_os": os.environ.get("RUNNER_OS"),
        "runs_per_workload": RUNS, "samples_per_run": SAMPLES, "warmups": WARMUPS,
        "batch": BATCH, "timeout_seconds": TIMEOUT, "rss_interval_seconds": RSS_INTERVAL,
        "rss_note": "sampled process working set/HWM, not per-invocation physical memory",
        "workloads": SHAPES,
    })
    report = {}
    success = True
    for workload in SHAPES:
        output = root / workload
        output.mkdir(exist_ok=True)
        runs = []
        valid_rows = []
        for number in range(1, RUNS + 1):
            info, rows = run_one(binary, output, workload, number)
            runs.append(info)
            if info["valid"]:
                valid_rows.extend(rows)
        valid_count = sum(r["valid"] for r in runs)
        report[workload] = {
            "valid_runs": valid_count, "total_runs": RUNS,
            "aggregate_valid_runs_only": summarize(valid_rows),
            "runs": runs,
            "note": "no latency gate; zero during_call observations means insufficient evidence",
        }
        success = success and valid_count == RUNS
    json_write(root / "summary.json", report)
    print(json.dumps({
        name: {"valid_runs": group["valid_runs"],
               "aggregate": group["aggregate_valid_runs_only"]}
        for name, group in report.items()
    }, separators=(",", ":")))
    return 0 if success else 1


if __name__ == "__main__":
    raise SystemExit(main())
