"""F4d.6e: same-machine, paired data benchmark of two source snapshots.

Build isolated release binaries offline, then reuse F4d.5a's exact workload,
worker, correctness oracles, journal checks, and independent RSS sampling.
Never modify the checkout, install dependencies, or time the build itself.
"""
import argparse
import json
import os
import platform
import random
import shutil
import statistics
import subprocess
import tempfile
from pathlib import Path
from zipfile import ZipFile

import data_benchmark as bench

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BASELINE = HERE / "f4d6_baseline.zip"
REPLACED = (
    "src/xml.rs", "src/decode.rs", "src/decode/numbers.rs",
    "src/decode/resources.rs", "src/decode/walker.rs",
)
CODEC = Path("tooling/xlsx-poc")
CANDIDATE = "absoluta-candidate"
ORIGINAL = "absoluta-f4d6a"
SIZES = bench.SIZES
SEED = bench.SEED
BUILD_FLAGS = ("build", "-p", "absoluta-cli", "--features", "experimental-files",
               "--release", "--locked", "--offline")
EXPECTED_PACKAGES = {
    "openpyxl": "3.1.5", "pandas": "3.1.2",
    "python-calamine": "0.11.0", "psutil": "7.2.2",
}


def copy_sources(root, dest):
    """Only copy the workspace's build inputs, never its .git or targets."""
    dest.mkdir()
    for name in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml"):
        shutil.copyfile(root / name, dest / name)
    for name in ("README.md", ".cargo/config.toml", ".cargo/config"):
        path = root / name
        if path.is_file():
            (dest / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(path, dest / name)
    for relative in (Path("crates"), CODEC, Path("examples")):
        shutil.copytree(root / relative, dest / relative,
                        ignore=shutil.ignore_patterns("target", ".git", "__pycache__"))


def source_hashes(root):
    return {name: bench.sha((root / CODEC / name).read_bytes()) for name in REPLACED}


def restore_baseline(dest):
    with ZipFile(BASELINE) as archive:
        expected = json.loads(archive.read("sha256.json"))
        if set(expected) != set(REPLACED) or sorted(archive.namelist()) != sorted((*REPLACED, "sha256.json")):
            raise RuntimeError("unexpected baseline file set")
        for name in REPLACED:
            payload = archive.read(name)
            bench.require(bench.sha(payload) == expected[name], "baseline source changed")
            (dest / CODEC / name).write_bytes(payload)
    bench.require(source_hashes(dest) == expected, "baseline source snapshot mismatch")
    return expected


def build(root, target):
    subprocess.run(["cargo", *BUILD_FLAGS, "--target-dir", str(target)], cwd=root, check=True)
    suffix = ".exe" if os.name == "nt" else ""
    binary = target / "release" / ("absoluta" + suffix)
    return binary.resolve(strict=True)


def block_specs():
    specs = []
    for n in SIZES:
        specs.extend((fmt, n, False) for fmt in ("json", "xlsx"))
        specs.extend((fmt, n, True) for fmt in ("csv", "json", "xlsx"))
    random.Random(SEED).shuffle(specs)
    return specs


def participants(fmt, inspect):
    refs = () if inspect else tuple(e for e in bench.ENGINES[fmt] if e != "absoluta")
    return (CANDIDATE, ORIGINAL, *refs)


def rotated_orders(engines, rounds, seed):
    # Balanced position over a full cycle. Randomize the initial order, then
    # rotate deterministically; samples stay serial, not simultaneous.
    first = list(engines)
    random.Random(seed).shuffle(first)
    return [first[i % len(first):] + first[:i % len(first)] for i in range(rounds)]


def measured_block(fmt, n, inspect, binaries, repetitions, seed):
    engines = participants(fmt, inspect)
    raw = bench.input_bytes(fmt, n)
    def run(label, memory=False):
        return bench.one("absoluta" if label in binaries else label,
                         binaries.get(label), fmt, n, raw, inspect, memory)
    warmups = rotated_orders(engines, 1, seed)[0]
    for label in warmups:
        run(label)
    samples = {label: [] for label in engines}
    orders = rotated_orders(engines, repetitions, seed + 1)
    for order in orders:
        for label in order:
            samples[label].append(run(label))
    memory_order = rotated_orders(engines, 1, seed + 2)[0]
    memory = {label: run(label, True) for label in memory_order}
    for value in memory.values():
        bench.require(value["rss_samples"] > 0 and
                      value["sampled_tree_rss_peak_bytes"] is not None,
                      "RSS pass returned no observation")
    groups = []
    for label in engines:
        times = [s["ms"] for s in samples[label]]
        bench.require(all(t > 0 for t in times), "invalid time sample")
        groups.append({
            "engine": label, "format": fmt, "operation": "inspect" if inspect else "filter_to_csv",
            "input_rows": n, "input_bytes": len(raw), "input_sha256": bench.sha(raw),
            "warmups": 1, "median_ms": statistics.median(times),
            "min_ms": min(times), "max_ms": max(times),
            "samples": samples[label], "memory": memory[label],
        })
    return groups, {"format": fmt, "rows": n, "inspect": inspect,
                    "warmup_order": warmups, "timed_orders": orders, "memory_order": memory_order}


def summarize(groups):
    by = {g["engine"]: g for g in groups}
    a, b = by[CANDIDATE], by[ORIGINAL]
    ratio = a["median_ms"] / b["median_ms"]
    result = {"format": a["format"], "rows": a["input_rows"], "operation": a["operation"],
              "candidate_ms": a["median_ms"], "baseline_ms": b["median_ms"],
              "reduction_pct": 100 * (1 - ratio),
              "paired_median_ratio": statistics.median(
                  x["ms"] / y["ms"] for x, y in zip(a["samples"], b["samples"])),
              "candidate_rss_bytes": a["memory"]["sampled_tree_rss_peak_bytes"],
              "baseline_rss_bytes": b["memory"]["sampled_tree_rss_peak_bytes"]}
    if "calamine" in by:
        cal = by["calamine"]
        result["calamine_ms"] = cal["median_ms"]
        result["calamine_rss_bytes"] = cal["memory"]["sampled_tree_rss_peak_bytes"]
        result["candidate_vs_calamine_reduction_pct"] = 100 * (1 - a["median_ms"] / cal["median_ms"])
        result["target_at_least_5pct"] = a["median_ms"] <= 0.95 * cal["median_ms"]
    return result


def verify_historical_corpus():
    reference = json.loads((ROOT / "docs/F4d_5_RESULTADOS_WINDOWS.json").read_text(encoding="utf-8-sig"))
    bench.require(reference["complete"], "historical report incomplete")
    hashes = {}
    for group in reference["results"]:
        key = (group["format"], group["input_rows"])
        expected = group["input_sha256"]
        bench.require(hashes.setdefault(key, expected) == expected, "historical fixture hashes disagree")
    for fmt in ("csv", "json", "xlsx"):
        for n in SIZES:
            bench.require(hashes.get((fmt, n)) == bench.sha(bench.input_bytes(fmt, n)),
                          f"historical fixture mismatch: {fmt} {n}")
    return {f"{fmt}:{n}": digest for (fmt, n), digest in sorted(hashes.items())}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--repetitions", type=int, default=7)
    args = parser.parse_args()
    if not 3 <= args.repetitions <= 15 or args.output.exists():
        parser.error("repetitions must be 3..15; output must be a new file")
    packages = bench.versions()
    if packages != EXPECTED_PACKAGES:
        parser.error(f"reference package versions differ: {packages}; expected {EXPECTED_PACKAGES}")
    import psutil
    historical_hashes = verify_historical_corpus()
    report = {
        "protocol": "F4d.6e-paired-v1", "seed": SEED,
        "repetitions": args.repetitions, "memory_requested": True,
        "os": platform.platform(), "architecture": platform.machine(),
        "cpu": platform.processor(), "logical_cpus": os.cpu_count(),
        "ram_bytes": psutil.virtual_memory().total,
        "filesystem": bench.fs_type(tempfile.gettempdir()),
        "python": platform.python_version(), "packages": packages,
        "thread_environment": bench.THREAD_ENV, "build_flags": list(BUILD_FLAGS),
        "rustc": bench.query(["rustc", "--version"], ROOT),
        "git_commit": bench.query(["git", "rev-parse", "HEAD"], ROOT),
        "git_status_short": bench.query(["git", "status", "--short"], ROOT),
        "cargo_lock_sha256": bench.sha((ROOT / "Cargo.lock").read_bytes()),
        "baseline_archive_sha256": bench.sha(BASELINE.read_bytes()),
        "historical_fixture_sha256": historical_hashes,
        "harness_hashes": {name: bench.sha((HERE / name).read_bytes()) for name in
                           ("data_compare.py", "data_benchmark.py", "data_worker.py", "csv_benchmark.py")},
        "results": [], "orders": [], "comparisons": [], "probes": {},
        "complete": False,
    }
    with args.output.open("x", encoding="utf-8") as out:
        try:
            with tempfile.TemporaryDirectory(prefix="abs-f4d6e-") as temp:
                parent = Path(temp)
                candidate_root = parent / "candidate"
                original_root = parent / "baseline"
                copy_sources(ROOT, candidate_root)
                copy_sources(candidate_root, original_root)
                report["candidate_source_sha256"] = source_hashes(candidate_root)
                report["baseline_source_sha256"] = restore_baseline(original_root)
                bench.require(report["candidate_source_sha256"] != report["baseline_source_sha256"],
                              "source snapshots are identical")
                binaries = {}
                for label, source, target in (
                    (ORIGINAL, original_root, parent / "target-baseline"),
                    (CANDIDATE, candidate_root, parent / "target-candidate"),
                ):
                    print(f"Building {label} offline...", flush=True)
                    binaries[label] = build(source, target)
                report["binary_sha256"] = {label: bench.sha(p.read_bytes()) for label, p in binaries.items()}
                bench.require(len(set(report["binary_sha256"].values())) == 2, "binaries are identical")
                report["binary_version"] = {label: bench.query([str(p), "--version"], ROOT)
                                            for label, p in binaries.items()}
                for label, binary in binaries.items():
                    report["probes"][label] = bench.negative_probes(binary)
                    print(f"PASS {label}: 4 negative probes", flush=True)
                for index, (fmt, n, inspect) in enumerate(block_specs()):
                    groups, order = measured_block(fmt, n, inspect, binaries, args.repetitions, SEED + index * 13)
                    report["results"].extend(groups)
                    report["orders"].append(order)
                    summary = summarize(groups)
                    report["comparisons"].append(summary)
                    for group in groups:
                        print(f"{n:5} {fmt:4} {group['operation']:13} {group['engine']:20} "
                              f"{group['median_ms']:9.3f} ms ({args.repetitions} valid)", flush=True)
                expected_groups = sum(len(participants(fmt, inspect)) for fmt, _, inspect in block_specs())
                bench.require(len(report["results"]) == expected_groups == 42, "incomplete groups")
                bench.require(len(report["probes"]) == 2 and all(len(p) == 4 for p in report["probes"].values()),
                              "incomplete probes")
                report["complete"] = True
        except Exception as exc:
            report["error"] = f"{type(exc).__name__}: {exc}"
            raise
        finally:
            json.dump(report, out, ensure_ascii=False, indent=2)
    print("Report:", args.output)


if __name__ == "__main__":
    main()
