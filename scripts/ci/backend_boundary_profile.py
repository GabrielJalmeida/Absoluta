"""E4.2b-v1: bounded synthetic text/frame timing evidence, no latency gate."""
import argparse
import collections
import datetime
import json
import os
import pathlib
import platform
import statistics
import subprocess
import time

from backend_control_profile import (
    command, digest, json_write, quantiles, rss_reader,
)

RUNS = 5
WARMUPS = 3
SAMPLES = 31
BATCH = 64
TIMEOUT = 30
RSS_INTERVAL = 0.005
TEXT_BYTES = 256 * 1024
DEPTH = 12
WORKLOADS = ("text", "frames")
GROUPS = (("benign", "isolated"), ("cancel", "idle"),
          ("cancel", "neighbor"), ("deadline", None))
COUNTERS = ("steps", "text_bytes", "list_items", "frames", "peak_depth")


def natural(value):
    return type(value) is int and value >= 0


def target_work(usage, workload):
    return (usage["text_bytes"] > TEXT_BYTES if workload == "text"
            else usage["peak_depth"] >= DEPTH)


def valid_usage(usage):
    return (isinstance(usage, dict)
            and all(natural(usage.get(k)) for k in COUNTERS)
            and usage["steps"] <= 2_000_000
            and usage["text_bytes"] <= 512 * 1024 * 1024
            and usage["list_items"] <= 100_000
            and usage["peak_depth"] <= min(32, usage["frames"]))


def valid_batch(values):
    return (isinstance(values, list) and len(values) == BATCH
            and all(natural(n) for n in values))


def validate(rows, workload):
    """Reject malformed/duplicate/incomplete records, never gate latency.

    Only valid complete runs feed aggregates; raw records survive failures.
    """
    expected_ids = set(range(WARMUPS + SAMPLES))
    seen = collections.defaultdict(set)
    if not all(isinstance(r, dict) and r.get("workload") == workload for r in rows):
        return "invalid row or workload"
    protocols = [r for r in rows if r.get("kind") == "protocol"]
    full = [r for r in rows if r.get("kind") == "full"]
    if len(protocols) != 1 or len(full) != 1:
        return "missing or duplicate protocol/full record"
    protocol = protocols[0]
    fields = {
        "version": "E4.2b-v1", "warmups": WARMUPS, "samples": SAMPLES,
        "benign_batch": BATCH, "signal_delay_ns": 2_000_000,
        "watchdog_ns": 5_000_000_000, "max_steps": 2_000_000,
        "max_total_text_bytes": 512 * 1024 * 1024,
        "max_text_bytes": TEXT_BYTES, "max_call_depth": 32,
        "max_total_list_items": 100_000,
        "input_text_bytes": TEXT_BYTES if workload == "text" else 0,
        "helper_depth": DEPTH if workload == "frames" else 0,
    }
    if any(protocol.get(k) != v for k, v in fields.items()):
        return "protocol mismatch"
    reference = full[0].get("usage")
    expected_result = 512 if workload == "text" else 24_577
    if (full[0].get("result") != expected_result
            or not natural(full[0].get("invocation_ns"))
            or not valid_usage(reference)
            or not target_work(reference, workload)):
        return "invalid complete reference"
    if workload == "frames" and reference["peak_depth"] != DEPTH + 1:
        return "unexpected full frame depth"
    for row in rows:
        kind = row.get("kind")
        if kind in ("protocol", "full"):
            continue
        group = (kind, row.get("scenario"))
        if group not in GROUPS:
            return "unexpected group"
        sample = row.get("sample")
        if (not natural(sample) or sample not in expected_ids
                or sample in seen[group]
                or row.get("warmup") is not (sample < WARMUPS)):
            return "invalid sample id or warmup flag"
        seen[group].add(sample)
        if kind == "benign":
            if not valid_batch(row.get("latency_ns")):
                return "invalid benign batch"
            continue
        usage = row.get("usage")
        if usage is not None:
            if not valid_usage(usage):
                return "invalid usage"
            if any(usage[k] > reference[k] for k in COUNTERS):
                return "partial usage exceeds complete reference"
        if not natural(row.get("invocation_ns")):
            return "invalid invocation duration"
        status = row.get("classification")
        lag = row.get("lag_ns")
        active = usage is not None and target_work(usage, workload)
        if status == "active":
            if not active or not natural(lag) or lag > row["invocation_ns"]:
                return "invalid active lag or target evidence"
        elif status == "early_active":
            if usage is None or active or usage["steps"] == 0 or lag is not None:
                return "invalid early active classification"
        elif status == "before_work":
            if (usage is not None and usage["steps"] != 0) or lag is not None:
                return "invalid before work classification"
        elif status == "completed":
            if usage != reference or lag is not None:
                return "invalid completed classification"
        else:
            return "unexpected outcome"
        if group == ("cancel", "neighbor"):
            if (type(row.get("neighbor_full_overlap")) is not bool
                    or not valid_batch(row.get("neighbor_latency_ns"))):
                return "invalid neighboring batch"
        elif group == ("cancel", "idle"):
            if row.get("neighbor_full_overlap") is not None or row.get("neighbor_latency_ns") is not None:
                return "unexpected neighboring batch"
    if any(seen[group] != expected_ids for group in GROUPS):
        return "missing sample"
    return None


def summarize(rows):
    measured = [r for r in rows if r.get("warmup") is False]
    result = {"complete_reference": quantiles(
        [r["invocation_ns"] for r in rows if r["kind"] == "full"])}
    for name, kind, scenario in (
        ("cancel_idle", "cancel", "idle"),
        ("cancel_neighbor", "cancel", "neighbor"),
        ("deadline", "deadline", None),
    ):
        group = [r for r in measured if r["kind"] == kind and r.get("scenario") == scenario]
        result[name] = {
            "attempts": len(group),
            "classifications": dict(collections.Counter(r["classification"] for r in group)),
            "active_lag": quantiles([r["lag_ns"] for r in group if r["classification"] == "active"]),
        }
    isolated = [r for r in measured if r["kind"] == "benign"]
    neighbor = [r for r in measured if r["kind"] == "cancel" and r.get("scenario") == "neighbor"]
    eligible = [r for r in neighbor if r["neighbor_full_overlap"]]
    result["benign_isolated"] = quantiles([n for r in isolated for n in r["latency_ns"]])
    result["benign_full_overlap"] = {
        "attempted_batches": len(neighbor),
        "eligible_batches": len(eligible),
        **quantiles([n for r in eligible for n in r["neighbor_latency_ns"]]),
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
                    samples.append({"elapsed_ns": elapsed, "rss_bytes": rss, "reported_peak_bytes": peak})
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
        "target/release/examples/backend_boundary_profile" + (".exe" if os.name == "nt" else "")))
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    root = args.output.resolve()
    root.mkdir(parents=True, exist_ok=True)
    json_write(root / "metadata.json", {
        "protocol": "E4.2b-v1", "git_sha": command("git", "rev-parse", "HEAD"),
        "timestamp_utc": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "build": "release, default features, locked",
        "cargo_lock_sha256": digest(pathlib.Path("Cargo.lock")),
        "fixture_source_sha256": digest(pathlib.Path("crates/absoluta-core/examples/backend_boundary_profile.rs")),
        "collector_sha256": digest(pathlib.Path(__file__).resolve()),
        "binary_sha256": digest(binary), "rustc": command("rustc", "-Vv"),
        "cargo": command("cargo", "-V"), "platform": platform.platform(),
        "processor": platform.processor(), "machine": platform.machine(),
        "logical_cpu_count": os.cpu_count(), "runner_os": os.environ.get("RUNNER_OS"),
        "runs_per_workload": RUNS, "samples_per_run": SAMPLES, "warmups": WARMUPS,
        "timeout_seconds": TIMEOUT, "rss_interval_seconds": RSS_INTERVAL,
        "rss_note": "sampled process working set/HWM, not per-invocation physical memory",
        "workloads": list(WORKLOADS),
    })
    report = {}
    success = True
    for workload in WORKLOADS:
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
        aggregate = summarize(valid_rows)
        medians = {}
        for scenario in ("cancel_idle", "cancel_neighbor", "deadline"):
            values = [r["summary"][scenario]["active_lag"]["p50_ns"]
                      for r in runs if r["valid"]]
            values = [v for v in values if v is not None]
            medians[scenario] = statistics.median(values) if values else None
        report[workload] = {
            "valid_runs": valid_count, "total_runs": RUNS,
            "aggregate_valid_runs_only": aggregate,
            "median_of_run_p50_ns": medians, "runs": runs,
            "note": "no latency gate; empty active series or overlap means insufficient evidence",
        }
        success = success and valid_count == RUNS
    json_write(root / "summary.json", report)
    print(json.dumps(report, separators=(",", ":")))
    return 0 if success else 1


if __name__ == "__main__":
    raise SystemExit(main())
