"""F4d.6i: paired pure XLSX profile, isolate the one changed xml.rs file."""
import argparse
import json
from pathlib import Path
import tempfile
from zipfile import ZipFile

import compare_pure_codec as pure

bench = pure.bench
pair = pure.compare
HERE = Path(__file__).resolve().parent
BASELINE = HERE / "f4d6g_xml_baseline.zip"
FILE = "src/xml.rs"
OLD = "f4d6g"
NEW = "f4d6i"


def digest(root):
    return bench.sha((root / pair.CODEC / FILE).read_bytes())


def restore(root, archive=BASELINE):
    with ZipFile(archive) as z:
        bench.require(sorted(z.namelist()) == sorted((FILE, "sha256.json")),
                      "unexpected xml baseline entries")
        expected = json.loads(z.read("sha256.json"))
        bench.require(set(expected) == {FILE}, "unexpected baseline hashes")
        data = z.read(FILE)
        bench.require(bench.sha(data) == expected[FILE], "baseline digest mismatch")
    (root / pair.CODEC / FILE).write_bytes(data)
    bench.require(digest(root) == expected[FILE], "restore mismatch")
    return expected[FILE]


def orders():
    return [(OLD, NEW) if i % 2 == 0 else (NEW, OLD) for i in range(pure.ROUNDS)]


def summarize(samples):
    # Reuse the original median-of-medians computation without changing
    # the earlier benchmark's inputs, labels or protocol.
    return pure.summarize({pure.OLD: samples[OLD], pure.NEW: samples[NEW]})


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--output", required=True, type=Path)
    args = p.parse_args()
    if args.output.exists():
        p.error("report must be a new file")
    original = digest(pair.ROOT)
    report = {
        "protocol": "F4d.6i-paired-pure-v1", "complete": False,
        "rounds": pure.ROUNDS, "samples_per_profile": 7, "orders": orders(),
        "rustc": bench.query(["rustc", "--version"], pair.ROOT),
        "build_flags": list(pure.FLAGS),
        "fixture_sha256": pair.verify_historical_corpus(),
        "cargo_lock_sha256": bench.sha((pair.ROOT / "Cargo.lock").read_bytes()),
        "candidate_sha256": {FILE: original},
        "base_archive_sha256": bench.sha(BASELINE.read_bytes()),
        "harness_sha256": {name: bench.sha((HERE / name).read_bytes()) for name in (
            "compare_xml_attributes.py", "compare_pure_codec.py", "data_compare.py", "data_benchmark.py")},
        "samples": {OLD: [], NEW: []},
    }
    with args.output.open("x", encoding="utf-8") as out:
        try:
            with tempfile.TemporaryDirectory(prefix="abs-f4d6i-") as tmp:
                base = Path(tmp)
                sources = {label: base / label for label in (OLD, NEW)}
                pair.copy_sources(pair.ROOT, sources[NEW])
                pair.copy_sources(sources[NEW], sources[OLD])
                old_digest = restore(sources[OLD])
                report["baseline_sha256"] = {FILE: old_digest}
                bench.require(digest(sources[NEW]) == original != old_digest, "snapshots not distinct")
                binaries = {label: pure.build(sources[label], base / ("target-" + label))
                            for label in (OLD, NEW)}
                report["binary_sha256"] = {k: bench.sha(v.read_bytes()) for k, v in binaries.items()}
                bench.require(len(set(report["binary_sha256"].values())) == 2, "identical binaries")
                for label in (OLD, NEW):
                    pure.run(binaries[label], sources[label])
                for order in orders():
                    for label in order:
                        report["samples"][label].append(pure.run(binaries[label], sources[label]))
                report["comparisons"] = summarize(report["samples"])
                for row in report["comparisons"]:
                    print(f'PURE_COMPARE rows={row["rows"]} baseline_ms={row["baseline_ms"]:.3f} '
                          f'candidate_ms={row["candidate_ms"]:.3f} reduction_pct={row["reduction_pct"]:.2f} '
                          f'baseline_read_ms={row["baseline_read_ms"]:.3f} '
                          f'candidate_read_ms={row["candidate_read_ms"]:.3f}', flush=True)
                bench.require(digest(pair.ROOT) == original, "checkout xml.rs changed")
                report["complete"] = True
        except Exception as exc:
            report["error"] = f"{type(exc).__name__}: {exc}"
            raise
        finally:
            json.dump(report, out, indent=2, ensure_ascii=False)
            out.write("\n")
    print(f"Report: {args.output}")


if __name__ == "__main__":
    main()
