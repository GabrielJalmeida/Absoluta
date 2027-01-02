"""E3-v1: run the actual Rust fixture in fresh processes; no network/effects."""
import argparse
import hashlib
import itertools
import json
import math
import os
import pathlib
import platform
import random
import statistics
import subprocess
import sys
import time

from backend_control_profile import rss_reader

MODELS = ("A", "B", "C")
WORKLOADS = ("pure", "mixed")
ORDERS = ("ABC", "BCA", "CAB", "CBA", "ACB")
PER_TRIAL = 200
REPETITIONS = 5
CANCEL_SAMPLES = 4
TARGET = "backend_execution_contract"
TEST = "e3_sync::benchmark_process"
DOMAIN_TEST = "e3_sync::benchmark_domain_process"
ROOT = pathlib.Path(__file__).resolve().parents[2]


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def command(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True).strip()


def percentile(values, fraction):
    if not values:
        raise ValueError("empty sample")
    ordered = sorted(values)
    return ordered[max(0, math.ceil(len(ordered) * fraction) - 1)]


def compile_fixture():
    run = subprocess.run(
        ["cargo", "test", "-p", "absoluta-core", "--test", TARGET,
         "--release", "--locked", "--offline", "--no-run", "--message-format=json"],
        cwd=ROOT, check=True, capture_output=True, text=True, timeout=600,
    )
    candidates = []
    for line in run.stdout.splitlines():
        data = json.loads(line)
        if (data.get("reason") == "compiler-artifact"
                and data.get("target", {}).get("name") == TARGET
                and data.get("executable")):
            candidates.append(pathlib.Path(data["executable"]))
    if len(candidates) != 1 or not candidates[0].is_file():
        raise RuntimeError(f"expected an exact test executable: {candidates}")
    return candidates[0]


def parse_trial(raw, workload, domain=False):
    records, wall, cancel, accounting = [], [], [], []
    for line in raw.splitlines():
        if "E3|" in line:
            fields = line.split("E3|", 1)[1].split("|")
            p, seq, lat, worker, io = map(int, fields)
            records.append({"principal": p, "sequence": seq, "latency_ns": lat,
                            "worker_ns": worker, "io_ns": io})
        elif "E3D|" in line:
            p, seq, steps, text_bytes, list_items = map(int, line.split("E3D|", 1)[1].split("|"))
            accounting.append((p, seq, steps, text_bytes, list_items))
        elif "E3WALL|" in line:
            wall.append(int(line.split("E3WALL|", 1)[1]))
        elif "E3CANCEL|" in line:
            cancel.append(int(line.split("E3CANCEL|", 1)[1]))
    expected = [(p, seq) for p in range(1, 5) for seq in range(7, 57)]
    assert len(records) == PER_TRIAL and len(wall) == 1 and wall[0] > 0
    assert [(r["principal"], r["sequence"]) for r in records] == expected
    assert len(cancel) == CANCEL_SAMPLES and all(x > 0 for x in cancel)
    if domain:
        assert [(p, seq) for p, seq, *_ in accounting] == expected
        for row, (_, _, steps, text_bytes, list_items) in zip(records, accounting):
            assert 0 < steps <= 100_000
            assert 0 < text_bytes <= 128 * 1024
            assert 0 < list_items <= 16 * 1024
            row.update(domain_steps=steps, domain_text_bytes=text_bytes, domain_list_items=list_items)
    else:
        assert not accounting
    assert all(r["latency_ns"] > 0 and r["worker_ns"] > 0 for r in records)
    for r in records:
        kind = (r["principal"] + r["sequence"]) % 4
        active_io = workload == "mixed" and kind < 2
        assert (r["io_ns"] > 0) == active_io
        if active_io:
            assert r["io_ns"] >= (5_000_000 if kind == 0 else 50_000_000)
    assert sum(r["worker_ns"] for r in records) <= 2 * wall[0]
    assert sum(r["io_ns"] for r in records) <= 2 * wall[0]
    return records, wall[0], cancel


def run_trial(binary, output, number, workload, model, domain=False):
    log_path = output / f"{number}-{workload}-{model}.log"
    env = dict(os.environ, ABS_E3_MODEL=model, ABS_E3_WORKLOAD=workload)
    memory = []
    invalid_memory = []
    missing_memory = 0
    with log_path.open("wb") as log:
        process = subprocess.Popen(
            [str(binary), "--ignored", "--exact", DOMAIN_TEST if domain else TEST,
             "--nocapture", "--test-threads=1"],
            env=env, cwd=ROOT, stdout=log, stderr=subprocess.STDOUT,
        )
        sample, close = rss_reader(process.pid)
        try:
            start = time.monotonic()
            while process.poll() is None:
                row = sample()
                if row is None:
                    missing_memory += 1
                elif row[0] > 0 and row[1] >= row[0]:
                    memory.append(row)
                else:
                    # A process may expose zero/transient counters during startup or exit.
                    # Preserve every invalid observation instead of treating it as RSS.
                    invalid_memory.append(row)
                if time.monotonic() - start > 45:
                    raise TimeoutError(f"trial {number} {workload} {model}")
                time.sleep(0.005)
            if process.returncode:
                raise RuntimeError(f"trial failed: {log_path.read_text(errors='replace')[-4000:]}")
        finally:
            if process.poll() is None:
                process.kill()
                process.wait(timeout=10)
            close()
    raw = log_path.read_text(encoding="utf-8", errors="strict")
    records, wall, cancel = parse_trial(raw, workload, domain)
    if not memory:
        raise RuntimeError(
            f"no valid process memory evidence: missing={missing_memory}, invalid={invalid_memory}"
        )
    return {
        "round": number, "workload": workload, "model": model,
        "wall_ns": wall, "records": records, "cancel_ns": cancel,
        "rss_samples": memory, "rss_invalid_samples": invalid_memory,
        "rss_missing_samples": missing_memory, "log_sha256": sha256(log_path),
        "log": log_path.name,
    }


def metrics(trials):
    records = [r for t in trials for r in t["records"]]
    ns = [r["latency_ns"] for r in records]
    assert len(records) == PER_TRIAL * REPETITIONS
    cancel = [v for t in trials for v in t["cancel_ns"]]
    return {
        "successes": len(records),
        "throughput_per_s_median": statistics.median(PER_TRIAL * 1e9 / t["wall_ns"] for t in trials),
        "p50_ms": percentile(ns, .50) / 1e6,
        "p95_ms": percentile(ns, .95) / 1e6,
        "p99_ms": percentile(ns, .99) / 1e6,
        "worker_occupancy_pct": 100 * sum(r["worker_ns"] for r in records) / (2 * sum(t["wall_ns"] for t in trials)),
        "io_occupancy_pct": 100 * sum(r["io_ns"] for r in records) / (2 * sum(t["wall_ns"] for t in trials)),
        "median_sampled_peak_mib": statistics.median(max(v[1] for v in t["rss_samples"]) for t in trials) / 2**20,
        "cancel_p95_ms_descriptive": percentile(cancel, .95) / 1e6,
        "cancel_samples": len(cancel),
        "rss_samples": sum(len(t["rss_samples"]) for t in trials),
        "rss_invalid_samples": sum(len(t["rss_invalid_samples"]) for t in trials),
        "rss_missing_samples": sum(t["rss_missing_samples"] for t in trials),
    }


def paired_interval(values):
    """Fixed-seed paired bootstrap of the mean percentage difference (five pairs)."""
    rng = random.Random(601)
    draws = sorted(statistics.mean(rng.choices(values, k=len(values))) for _ in range(10000))
    return [percentile(draws, .025), percentile(draws, .975)]


def summarize(trials):
    by = {(w, m): sorted(
        (t for t in trials if t["workload"] == w and t["model"] == m),
        key=lambda t: t["round"],
    ) for w, m in itertools.product(WORKLOADS, MODELS)}
    for selection in by.values():
        assert [t["round"] for t in selection] == list(range(1, REPETITIONS + 1))
    summary = {w: {m: metrics(by[w, m]) for m in MODELS} for w in WORKLOADS}
    decisions = {}
    for model in ("B", "C"):
        gains = [100 * (a["wall_ns"] / b["wall_ns"] - 1)
                 for a, b in zip(by["mixed", "A"], by["mixed", model])]
        pure_reg = [100 * (percentile([r["latency_ns"] for r in b["records"]], .95)
                          / percentile([r["latency_ns"] for r in a["records"]], .95) - 1)
                    for a, b in zip(by["pure", "A"], by["pure", model])]
        ci = paired_interval(gains)
        p95 = 100 * (summary["pure"][model]["p95_ms"] / summary["pure"]["A"]["p95_ms"] - 1)
        # Conservative screen, not runtime selection. No production SLO/physical quota.
        decisions[model] = {
            "mixed_throughput_gain_pct_by_pair": gains,
            "mixed_throughput_gain_pct_mean": statistics.mean(gains),
            "paired_bootstrap_95pct_mean_gain": ci,
            "pure_p95_regression_pct_by_pair": pure_reg,
            "pure_p95_regression_pct_aggregate": p95,
            "numeric_screen": statistics.mean(gains) >= 25 and ci[0] > 0 and p95 <= 10,
        }
    return summary, decisions


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", required=True, type=pathlib.Path)
    parser.add_argument("--fixture", choices=("scalar", "domain"), default="scalar")
    args = parser.parse_args()
    domain = args.fixture == "domain"
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    binary = compile_fixture()
    trials = []
    for number, order in enumerate(ORDERS, 1):
        workloads = WORKLOADS if number % 2 else tuple(reversed(WORKLOADS))
        for workload in workloads:
            for model in order:
                trial = run_trial(binary, output, number, workload, model, domain)
                trials.append(trial)
                print(f"E3 trial {number} {workload} {model}: {PER_TRIAL} successes", flush=True)
    if domain:
        # Identical checked evaluator accounting for every ticket in all
        # repetitions, both workloads and all three scheduling models.
        def accounting_trace(trial):
            return [(r["principal"], r["sequence"], r["domain_steps"],
                     r["domain_text_bytes"], r["domain_list_items"]) for r in trial["records"]]
        reference = accounting_trace(trials[0])
        assert all(accounting_trace(t) == reference for t in trials)
    summary, decisions = summarize(trials)
    paths = ("Cargo.lock", "crates/absoluta-core/tests/backend_execution_contract.rs",
             "crates/absoluta-core/tests/support/e3_sync.rs", "scripts/ci/backend_e3_comparison.py")
    if domain:
        paths += ("crates/absoluta-core/tests/support/e3_domain.rs",
                  "crates/absoluta-server/fixtures/domain_http.abs")
    report = {
        "protocol": "E3-domain-v1" if domain else "E3-v1", "commit": command("git", "rev-parse", "HEAD"),
        "host": platform.platform(), "machine": platform.machine(), "python": sys.version,
        "rustc": command("rustc", "--version"), "logical_cpus": os.cpu_count(),
        "github_run": os.getenv("GITHUB_RUN_ID"), "runner_os": os.getenv("RUNNER_OS"),
        "binary_sha256": sha256(binary),
        "source_hashes": {path: sha256(ROOT / path) for path in paths},
        "orders": list(ORDERS), "summary": summary, "numeric_screens": decisions,
        "trials": trials,
    }
    (output / "report.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    marker = "E3_DOMAIN_SUMMARY " if domain else "E3_SUMMARY "
    print(marker + json.dumps({"summary": summary, "numeric_screens": decisions}), flush=True)
    if domain:
        # A second compact ledger allows audit of the wall-time pairing and
        # logical accounting, without printing request bodies or catalog data.
        print("E3_DOMAIN_EVIDENCE " + json.dumps({
            "protocol": report["protocol"], "commit": report["commit"],
            "runner_os": report["runner_os"], "source_hashes": report["source_hashes"],
            "binary_sha256": report["binary_sha256"],
            "accounting_equal": True, "successes": len(trials) * PER_TRIAL,
            "cancel_samples": len(trials) * CANCEL_SAMPLES,
            "trials": [{"round": t["round"], "workload": t["workload"], "model": t["model"],
                        "wall_ns": t["wall_ns"], "log_sha256": t["log_sha256"],
                        "rss_valid_samples": len(t["rss_samples"])} for t in trials],
            "accounting_trace_sha256": hashlib.sha256(
                json.dumps(reference, separators=(",", ":")).encode("utf-8")).hexdigest(),
        }), flush=True)


if __name__ == "__main__":
    main()
