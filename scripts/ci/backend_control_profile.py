"""Run E4.1 release probes in five independent processes; preserve raw evidence.

No external dependencies, services or real request data. Timing thresholds
are not CI gates. Sampled process RSS is not per-invocation memory.
"""
import argparse
import collections
import datetime
import hashlib
import json
import math
import os
import pathlib
import platform
import statistics
import subprocess
import sys
import time

RUNS = 5
TIMEOUT_SECONDS = 30
RSS_INTERVAL_SECONDS = 0.005
SAMPLES = 31
WARMUPS = 3


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def command(*args):
    return subprocess.check_output(args, text=True, timeout=15).strip()


def json_write(path, value):
    path.write_text(json.dumps(value, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def rss_reader(pid):
    """Return (sample, close) callables; sample may return no reading."""
    if sys.platform.startswith("linux"):
        status = pathlib.Path(f"/proc/{pid}/status")

        def sample():
            try:
                fields = {}
                for line in status.read_text(encoding="utf-8").splitlines():
                    key, _, rest = line.partition(":")
                    if key in {"VmRSS", "VmHWM"}:
                        fields[key] = int(rest.split()[0]) * 1024
                if "VmRSS" in fields:
                    return fields["VmRSS"], fields.get("VmHWM", fields["VmRSS"])
            except (OSError, ValueError, IndexError):
                pass
            return None

        return sample, lambda: None
    if sys.platform == "win32":
        import ctypes
        from ctypes import wintypes

        class Counters(ctypes.Structure):
            _fields_ = [
                ("cb", wintypes.DWORD),
                ("PageFaultCount", wintypes.DWORD),
                *[(name, ctypes.c_size_t) for name in (
                    "PeakWorkingSetSize", "WorkingSetSize",
                    "QuotaPeakPagedPoolUsage", "QuotaPagedPoolUsage",
                    "QuotaPeakNonPagedPoolUsage", "QuotaNonPagedPoolUsage",
                    "PagefileUsage", "PeakPagefileUsage",
                )],
            ]

        kernel = ctypes.WinDLL("kernel32", use_last_error=True)
        psapi = ctypes.WinDLL("psapi", use_last_error=True)
        open_process = kernel.OpenProcess
        open_process.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
        open_process.restype = wintypes.HANDLE
        close_handle = kernel.CloseHandle
        close_handle.argtypes = [wintypes.HANDLE]
        close_handle.restype = wintypes.BOOL
        get_memory = psapi.GetProcessMemoryInfo
        get_memory.argtypes = [wintypes.HANDLE, ctypes.POINTER(Counters), wintypes.DWORD]
        get_memory.restype = wintypes.BOOL
        # Query and read access only; no writes or control of other processes.
        handle = open_process(0x0400 | 0x0010, False, pid)
        if not handle:
            return lambda: None, lambda: None

        def sample():
            data = Counters()
            data.cb = ctypes.sizeof(data)
            if get_memory(handle, ctypes.byref(data), data.cb):
                return int(data.WorkingSetSize), int(data.PeakWorkingSetSize)
            return None

        return sample, lambda: close_handle(handle)
    return lambda: None, lambda: None


def quantiles(values):
    """Nearest rank, with p99 withheld until at least 10,000 observations."""
    ordered = sorted(values)

    def at(percent):
        return ordered[math.ceil(len(ordered) * percent / 100) - 1] if ordered else None

    return {
        "count": len(ordered),
        "p50_ns": at(50),
        "p95_ns": at(95),
        "p99_ns": at(99) if len(ordered) >= 10_000 else None,
        "min_ns": ordered[0] if ordered else None,
        "max_ns": ordered[-1] if ordered else None,
    }


def summarize(rows):
    measured = [row for row in rows if not row.get("warmup", False)]
    result = {}
    for name, kind, scenario in [
        ("cancel_idle", "cancel", "idle"),
        ("cancel_neighbor", "cancel", "neighbor"),
        ("deadline", "deadline", None),
    ]:
        matching = [
            row for row in measured
            if row["kind"] == kind and (scenario is None or row.get("scenario") == scenario)
        ]
        active = [
            row["lag_ns"] for row in matching
            if row.get("classification") == "active" and row.get("lag_ns") is not None
        ]
        result[name] = {
            "attempts": len(matching),
            "classifications": dict(collections.Counter(row["classification"] for row in matching)),
            "active_lag": quantiles(active),
        }
    isolated = [r for r in measured if r["kind"] == "benign"]
    neighbor = [
        r for r in measured
        if r["kind"] == "cancel" and r.get("scenario") == "neighbor"
    ]
    eligible = [r for r in neighbor if r.get("neighbor_full_overlap") is True]
    result["benign_isolated"] = quantiles(
        [n for row in isolated for n in row["latency_ns"]]
    )
    result["benign_full_overlap"] = {
        "attempted_batches": len(neighbor),
        "eligible_batches": len(eligible),
        **quantiles([n for row in eligible for n in row["neighbor_latency_ns"]]),
    }
    result["noncooperative"] = {
        "probes": sum(r["kind"] == "noncooperative" for r in measured),
        "blocked_and_observed": sum(
            r["kind"] == "noncooperative" and r["blocked_until_explicit_release"]
            and r["observed_after_release"] for r in measured
        ),
    }
    return result


def run_one(binary, output, number):
    stdout = output / f"run_{number:02d}.jsonl"
    stderr = output / f"run_{number:02d}.stderr.txt"
    rss_path = output / f"run_{number:02d}.rss.jsonl"
    started = time.monotonic_ns()
    timeout = False
    samples = []
    with stdout.open("wb") as out, stderr.open("wb") as err:
        process = subprocess.Popen([str(binary)], stdout=out, stderr=err)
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
                if elapsed >= TIMEOUT_SECONDS * 1_000_000_000:
                    timeout = True
                    process.kill()
                    break
                time.sleep(RSS_INTERVAL_SECONDS)
        finally:
            close()
            if process.poll() is None:
                process.kill()
            process.wait()
    rss_path.write_text(
        "".join(json.dumps(row) + "\n" for row in samples), encoding="utf-8"
    )
    rows = []
    parse_errors = 0
    for line in stdout.read_text(encoding="utf-8", errors="replace").splitlines():
        try:
            row = json.loads(line)
            if not isinstance(row, dict) or "kind" not in row:
                raise ValueError("invalid row")
            rows.append(row)
        except (ValueError, TypeError):
            parse_errors += 1
    summary = summarize(rows)
    expected_samples = SAMPLES + WARMUPS
    expected_groups = [
        ("benign", "isolated"),
        ("cancel", "idle"),
        ("cancel", "neighbor"),
        ("deadline", None),
    ]
    complete = all(
        sum(r["kind"] == kind and (scenario is None or r.get("scenario") == scenario)
            for r in rows) == expected_samples
        for kind, scenario in expected_groups
    )
    complete = complete and sum(r["kind"] == "protocol" for r in rows) == 1
    complete = complete and sum(r["kind"] == "budget" for r in rows) == 2
    complete = complete and summary["noncooperative"]["blocked_and_observed"] == 1
    valid = process.returncode == 0 and not timeout and not parse_errors and complete
    info = {
        "run": number,
        "exit_code": process.returncode,
        "timed_out": timeout,
        "elapsed_ns": time.monotonic_ns() - started,
        "parse_errors": parse_errors,
        "complete": complete,
        "valid": valid,
        "rss_samples": len(samples),
        "sampled_peak_bytes": max((r["reported_peak_bytes"] for r in samples), default=None),
        "summary": summary,
    }
    return info, rows


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", required=True, type=pathlib.Path)
    parser.add_argument("--binary", type=pathlib.Path, default=pathlib.Path(
        "target/release/examples/backend_control_profile" + (".exe" if os.name == "nt" else "")
    ))
    args = parser.parse_args()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    binary = args.binary.resolve(strict=True)
    meta = {
        "protocol": "E4.1-v1",
        "timestamp_utc": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "git_sha": command("git", "rev-parse", "HEAD"),
        "cargo_lock_sha256": digest(pathlib.Path("Cargo.lock")),
        "fixture_source_sha256": digest(pathlib.Path("crates/absoluta-core/examples/backend_control_profile.rs")),
        "binary_sha256": digest(binary),
        "rustc": command("rustc", "-Vv"),
        "cargo": command("cargo", "-V"),
        "platform": platform.platform(),
        "machine": platform.machine(),
        "processor": platform.processor(),
        "logical_cpu_count": os.cpu_count(),
        "runner_os": os.environ.get("RUNNER_OS"),
        "build": "release, default features, locked",
        "runs": RUNS,
        "timeout_seconds": TIMEOUT_SECONDS,
        "rss_nominal_interval_seconds": RSS_INTERVAL_SECONDS,
        "rss_note": "sampled process working set/HWM; not per-invocation; may miss final peaks",
        "warmups_per_run": WARMUPS,
        "samples_per_run": SAMPLES,
        "fixture_seed": "fixed literal 1..100, no random inputs",
        "command": "cargo build -p absoluta-core --example backend_control_profile --release --locked --offline; python scripts/ci/backend_control_profile.py --output <dir>",
    }
    json_write(output / "metadata.json", meta)
    runs = []
    all_rows = []
    for number in range(1, RUNS + 1):
        info, rows = run_one(binary, output, number)
        runs.append(info)
        all_rows.extend(rows)
        json_write(output / f"run_{number:02d}.summary.json", info)
    aggregate = summarize(all_rows)
    medians = {}
    for scenario in ("cancel_idle", "cancel_neighbor", "deadline"):
        med = [r["summary"][scenario]["active_lag"]["p50_ns"] for r in runs if r["valid"]]
        med = [n for n in med if n is not None]
        medians[scenario] = statistics.median(med) if med else None
    report = {
        "valid_runs": sum(r["valid"] for r in runs),
        "total_runs": RUNS,
        "aggregate_including_partial_runs": aggregate,
        "median_of_valid_run_p50_ns": medians,
        "runs": runs,
        "note": "descriptive hosted runner measurements, no latency gate or executor ranking",
    }
    json_write(output / "summary.json", report)
    print(json.dumps(report, separators=(",", ":")))
    return 0 if all(r["valid"] for r in runs) else 1


if __name__ == "__main__":
    raise SystemExit(main())
