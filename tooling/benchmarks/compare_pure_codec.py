"""F4d.6g: isolated, paired comparison of the Core data profile.

Build the old and new codecs from the same checkout inputs in temporary
directories. The old snapshot restores precisely the four changed files.
The Rust example checks every typed row, provenance and exact CSV bytes
after each measurement. Profile medians are paired, not raw samples.
"""
import argparse
import json
import os
from pathlib import Path
import re
import statistics
import subprocess
import tempfile
from zipfile import ZipFile

import data_benchmark as bench
import data_compare as compare

HERE = Path(__file__).resolve().parent
BASELINE = HERE / "f4d6d_pure_baseline.zip"
FILES = ("src/xml.rs", "src/decode.rs", "src/decode/numbers.rs", "src/decode/walker.rs")
OLD = "f4d6d"
NEW = "candidate"
ROUNDS = 5
FLAGS = ("build", "-p", "absoluta-core", "--example", "data_profile",
         "--release", "--locked", "--offline")
FIELDS = ("read_ns", "filter_ns", "save_ns", "total_ns", "min_ns", "max_ns")
LINE = re.compile(r"CORE_PROFILE rows=(\d+) samples=7 " + " ".join(f"{k}=(\\d+)" for k in FIELDS))


def hashes(source):
    return {name: bench.sha((source / compare.CODEC / name).read_bytes()) for name in FILES}


def restore(source):
    with ZipFile(BASELINE) as archive:
        expected = json.loads(archive.read("sha256.json"))
        bench.require(set(expected) == set(FILES) and sorted(archive.namelist()) ==
                      sorted((*FILES, "sha256.json")), "unexpected baseline entries")
        # Check all entries before writing any of them.
        contents = {name: archive.read(name) for name in FILES}
        bench.require(all(bench.sha(contents[name]) == expected[name] for name in FILES),
                      "baseline digest mismatch")
        for name, payload in contents.items():
            (source / compare.CODEC / name).write_bytes(payload)
    bench.require(hashes(source) == expected, "baseline restore failed")
    return expected


def parse(stdout):
    records = {}
    for line in stdout.splitlines():
        match = LINE.fullmatch(line)
        bench.require(match is not None, f"unexpected Core profile line: {line[:180]}")
        n = int(match[1])
        bench.require(n not in records and n in bench.SIZES, "unexpected/duplicate profile size")
        row = dict(zip(FIELDS, map(int, match.groups()[1:])))
        bench.require(0 < row["min_ns"] <= row["total_ns"] <= row["max_ns"] and row["read_ns"] > 0,
                      "invalid profile timing")
        records[n] = row
    bench.require(set(records) == set(bench.SIZES), "missing profile size")
    return records


def orders():
    # Alternate positions exactly across the first four rounds; fifth
    # repeats the initial order. Print/report the order for reproducibility.
    return [(OLD, NEW) if i % 2 == 0 else (NEW, OLD) for i in range(ROUNDS)]


def run(binary, root):
    proc = subprocess.run([str(binary)], cwd=root, capture_output=True, text=True,
                          encoding="utf-8", errors="replace", timeout=120, check=False)
    bench.require(proc.returncode == 0 and not proc.stderr,
                  f"Core profile failed ({proc.returncode}): {proc.stderr[:500]}")
    return parse(proc.stdout)


def build(source, target):
    subprocess.run(["cargo", *FLAGS, "--target-dir", str(target)], cwd=source, check=True)
    suffix = ".exe" if os.name == "nt" else ""
    return (target / "release/examples" / ("data_profile" + suffix)).resolve(strict=True)


def summarize(samples):
    results = []
    for n in bench.SIZES:
        old = samples[OLD]
        new = samples[NEW]
        a = statistics.median(batch[n]["total_ns"] for batch in old)
        b = statistics.median(batch[n]["total_ns"] for batch in new)
        results.append({"rows": n, "baseline_ms": a / 1e6, "candidate_ms": b / 1e6,
                        "reduction_pct": (1 - b / a) * 100,
                        "paired_median_ratio": statistics.median(
                            x[n]["total_ns"] / y[n]["total_ns"] for x, y in zip(new, old)),
                        "baseline_read_ms": statistics.median(batch[n]["read_ns"] for batch in old) / 1e6,
                        "candidate_read_ms": statistics.median(batch[n]["read_ns"] for batch in new) / 1e6})
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    if args.output.exists():
        parser.error("report must be a new file")
    report = {"protocol": "F4d.6g-paired-pure-v1", "complete": False,
              "rounds": ROUNDS, "samples_per_profile": 7, "orders": orders(),
              "rustc": bench.query(["rustc", "--version"], compare.ROOT),
              "fixture_sha256": compare.verify_historical_corpus(),
              "candidate_sha256": hashes(compare.ROOT),
              "base_archive_sha256": bench.sha(BASELINE.read_bytes()),
              "samples": {OLD: [], NEW: []}}
    original = hashes(compare.ROOT)
    with args.output.open("x", encoding="utf-8") as out:
        try:
            with tempfile.TemporaryDirectory(prefix="abs-f4d6g-") as folder:
                parent = Path(folder)
                sources = {label: parent / label for label in (OLD, NEW)}
                compare.copy_sources(compare.ROOT, sources[NEW])
                compare.copy_sources(sources[NEW], sources[OLD])
                report["baseline_sha256"] = restore(sources[OLD])
                bench.require(hashes(sources[NEW]) == original and
                              report["baseline_sha256"] != original, "snapshots not distinct")
                binaries = {label: build(sources[label], parent / ("target-" + label)) for label in (OLD, NEW)}
                report["binary_sha256"] = {label: bench.sha(path.read_bytes()) for label, path in binaries.items()}
                bench.require(report["binary_sha256"][OLD] != report["binary_sha256"][NEW], "compiled binaries identical")
                for label in (OLD, NEW):
                    run(binaries[label], sources[label])  # correctness warmup
                for order in orders():
                    for label in order:
                        report["samples"][label].append(run(binaries[label], sources[label]))
                report["comparisons"] = summarize(report["samples"])
                for row in report["comparisons"]:
                    print(f'PURE_COMPARE rows={row["rows"]} baseline_ms={row["baseline_ms"]:.3f} '
                          f'candidate_ms={row["candidate_ms"]:.3f} reduction_pct={row["reduction_pct"]:.2f} '
                          f'baseline_read_ms={row["baseline_read_ms"]:.3f} candidate_read_ms={row["candidate_read_ms"]:.3f}', flush=True)
                bench.require(hashes(compare.ROOT) == original, "checkout codec changed")
                report["complete"] = True
        finally:
            json.dump(report, out, indent=2, ensure_ascii=False)
            out.write("\n")
    print(f"Report: {args.output}")


if __name__ == "__main__":
    main()
