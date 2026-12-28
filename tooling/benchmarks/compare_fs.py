"""F4d.6h: isolate the borrowed-directory-handle optimization end to end.

Build two offline snapshots with the SAME F4d.6g decoder and lockfile.
Compare only the three changed adapter files against the pre-change sources.
The same independent output and journal oracles from F4d.5 gate all samples.
"""
import argparse
import json
import os
import platform
import statistics
import tempfile
from pathlib import Path
from zipfile import ZipFile

import data_compare as pair
import data_benchmark as bench

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BASELINE = HERE / "f4d6g_fs_baseline.zip"
FILES = tuple(f"crates/absoluta-cli/src/file_adapter/{name}.rs" for name in
              ("mod", "identity", "write"))
CANDIDATE = "absoluta-f4d6h"
ORIGINAL = "absoluta-f4d6g"


def source_hashes(root):
    return {name: bench.sha((root / name).read_bytes()) for name in FILES}


def restore_baseline(root, archive=BASELINE):
    with ZipFile(archive) as z:
        expected = json.loads(z.read("sha256.json"))
        bench.require(set(expected) == set(FILES)
                      and sorted(z.namelist()) == sorted((*FILES, "sha256.json")),
                      "unexpected adapter baseline members")
        payloads = {name: z.read(name) for name in FILES}
        bench.require(all(bench.sha(payloads[name]) == expected[name] for name in FILES),
                      "adapter baseline hash mismatch")
    for name, data in payloads.items():
        (root / name).write_bytes(data)
    bench.require(source_hashes(root) == expected, "baseline restore mismatch")
    return expected


def participants(fmt, inspect):
    return (CANDIDATE, ORIGINAL, "calamine") if fmt == "xlsx" and not inspect else (
        CANDIDATE, ORIGINAL)


def measure(fmt, n, inspect, binaries, repetitions, seed):
    labels = participants(fmt, inspect)
    raw = bench.input_bytes(fmt, n)

    def run(label, memory=False):
        return bench.one("absoluta" if label in binaries else label,
                         binaries.get(label), fmt, n, raw, inspect, memory)

    warm = pair.rotated_orders(labels, 1, seed)[0]
    for label in warm:
        run(label)
    samples = {label: [] for label in labels}
    orders = pair.rotated_orders(labels, repetitions, seed + 1)
    for order in orders:
        for label in order:
            sample = run(label)
            bench.require(sample["ms"] > 0, "invalid measurement")
            samples[label].append(sample)
    memory_order = pair.rotated_orders(labels, 1, seed + 2)[0]
    memory = {label: run(label, True) for label in memory_order}
    bench.require(all(s["rss_samples"] > 0 and
                      s["sampled_tree_rss_peak_bytes"] is not None for s in memory.values()),
                  "missing RSS observation")
    medians = {label: statistics.median(s["ms"] for s in samples[label]) for label in labels}
    a, b = medians[CANDIDATE], medians[ORIGINAL]
    result = {
        "format": fmt, "rows": n, "operation": "inspect" if inspect else "filter_to_csv",
        "input_sha256": bench.sha(raw), "input_bytes": len(raw),
        "candidate_ms": a, "baseline_ms": b, "reduction_pct": 100 * (1 - a / b),
        "paired_median_ratio": statistics.median(
            x["ms"] / y["ms"] for x, y in zip(samples[CANDIDATE], samples[ORIGINAL])),
        "medians_ms": medians, "samples": samples, "memory": memory,
        "warmup_order": warm, "timed_orders": orders, "memory_order": memory_order,
    }
    if "calamine" in medians:
        result["calamine_ms"] = medians["calamine"]
        result["candidate_vs_calamine_reduction_pct"] = 100 * (1 - a / medians["calamine"])
        result["target_at_least_5pct"] = a <= 0.95 * medians["calamine"]
    return result


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--output", type=Path, required=True)
    p.add_argument("--repetitions", type=int, default=7)
    args = p.parse_args()
    if not 3 <= args.repetitions <= 15 or args.output.exists():
        p.error("repetitions must be 3..15 and output must be new")
    packages = bench.versions()
    # Only calamine and psutil are needed for this narrower comparison.
    for dependency in ("python-calamine", "psutil"):
        if packages[dependency] != pair.EXPECTED_PACKAGES[dependency]:
            p.error(f"{dependency} version differs: {packages[dependency]}")
    historical = pair.verify_historical_corpus()
    report = {
        "protocol": "F4d.6h-paired-v1", "complete": False,
        "repetitions": args.repetitions, "packages": packages,
        "platform": platform.platform(), "architecture": platform.machine(),
        "python": platform.python_version(), "filesystem": bench.fs_type(tempfile.gettempdir()),
        "rustc": bench.query(["rustc", "--version"], ROOT),
        "build_flags": list(pair.BUILD_FLAGS), "seed": bench.SEED,
        "thread_environment": bench.THREAD_ENV,
        "git_commit": bench.query(["git", "rev-parse", "HEAD"], ROOT),
        "git_status_short": bench.query(["git", "status", "--short"], ROOT),
        "cargo_lock_sha256": bench.sha((ROOT / "Cargo.lock").read_bytes()),
        "fixture_sha256": historical, "baseline_archive_sha256": bench.sha(BASELINE.read_bytes()),
        "harness_sha256": {name: bench.sha((HERE / name).read_bytes()) for name in (
            "compare_fs.py", "data_compare.py", "data_benchmark.py", "data_worker.py", "csv_benchmark.py")},
        "comparisons": [], "probes": {},
    }
    with args.output.open("x", encoding="utf-8") as out:
        try:
            with tempfile.TemporaryDirectory(prefix="abs-f4d6h-") as tmp:
                base = Path(tmp)
                candidate, baseline = base / "candidate", base / "baseline"
                pair.copy_sources(ROOT, candidate)
                pair.copy_sources(candidate, baseline)
                report["candidate_sha256"] = source_hashes(candidate)
                report["baseline_sha256"] = restore_baseline(baseline)
                bench.require(all(report["candidate_sha256"][f] != report["baseline_sha256"][f]
                                  for f in FILES), "adapter sources must differ")
                binaries = {ORIGINAL: pair.build(baseline, base / "target-baseline"),
                            CANDIDATE: pair.build(candidate, base / "target-candidate")}
                report["binary_sha256"] = {k: bench.sha(v.read_bytes()) for k, v in binaries.items()}
                bench.require(len(set(report["binary_sha256"].values())) == 2, "identical binary hashes")
                for label, binary in binaries.items():
                    report["probes"][label] = bench.negative_probes(binary)
                    bench.require(len(report["probes"][label]) == 4, "incomplete negative probes")
                    print(f"PASS {label}: 4 malformed-document probes", flush=True)
                for i, (fmt, n, inspect) in enumerate(pair.block_specs()):
                    row = measure(fmt, n, inspect, binaries, args.repetitions, bench.SEED + i * 13)
                    report["comparisons"].append(row)
                    cal = f" calamine={row['calamine_ms']:.3f} ms" if "calamine_ms" in row else ""
                    print(f"{n:5} {fmt:4} {row['operation']:13} "
                          f"before={row['baseline_ms']:.3f} ms after={row['candidate_ms']:.3f} ms "
                          f"reduction={row['reduction_pct']:+.2f}%{cal}", flush=True)
                bench.require(len(report["comparisons"]) == 15 and sum(
                    len(row["samples"]) for row in report["comparisons"]) == 33, "incomplete matrix")
                report["complete"] = True
        except Exception as exc:
            report["error"] = f"{type(exc).__name__}: {exc}"
            raise
        finally:
            json.dump(report, out, ensure_ascii=False, indent=2)
    print("Report:", args.output)


if __name__ == "__main__":
    main()
