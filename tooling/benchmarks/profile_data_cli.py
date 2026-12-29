"""F4d.6f: diagnostic-only external + internal timing of real file workloads.

Copies build inputs to a temporary directory, inserts timing spans in that
snapshot, and builds it offline. Never modifies the checkout or its targets.
Not a competitive benchmark: instrumentation and stderr add overhead.
"""
import argparse
from collections import defaultdict
import json
from pathlib import Path
import re
import statistics
import tempfile

import data_benchmark as bench
import data_compare as compare

ADAPTER = Path("crates/absoluta-cli/src/file_adapter/write.rs")
ROUNDS = 7
RUST_PROFILE = r'''

// Diagnostic snapshot only; never included in the normal shipped source.
thread_local! {
    static F4D6F_EVENTS: std::cell::RefCell<Vec<(&'static str, u128)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}
struct F4d6fSpan {
    name: &'static str,
    start: std::time::Instant,
}
impl F4d6fSpan {
    fn new(name: &'static str) -> Self {
        Self { name, start: std::time::Instant::now() }
    }
}
impl Drop for F4d6fSpan {
    fn drop(&mut self) {
        let ns = self.start.elapsed().as_nanos();
        F4D6F_EVENTS.with(|events| events.borrow_mut().push((self.name, ns)));
    }
}
fn f4d6f_phase<T>(name: &'static str, action: impl FnOnce() -> T) -> T {
    let _span = F4d6fSpan::new(name);
    action()
}
struct F4d6fDump;
impl Drop for F4d6fDump {
    fn drop(&mut self) {
        // Print only once the run timer and all nested spans have stopped.
        F4D6F_EVENTS.with(|events| {
            for (name, ns) in events.borrow_mut().drain(..) {
                eprintln!("ABS_PROFILE_F4D6F {name} {ns}");
            }
        });
    }
}
'''


def edit_once(source, pattern, replace):
    matches = list(re.finditer(pattern, source))
    bench.require(len(matches) == 1, f"profile anchor has {len(matches)} matches: {pattern}")
    return re.sub(pattern, replace, source, count=1)


def within(source, start, end, transform):
    """Only modify the designated implementation, never another same-named method."""
    left = source.index(start)
    right = source.index(end, left + len(start))
    return source[:left] + transform(source[left:right]) + source[right:]


def span_after_signature(source, signature, name, dump=False):
    extra = "\n    let _f4d6f_dump = F4d6fDump;" if dump else ""
    return edit_once(source, signature,
                     lambda m: m[0] + extra + f'\n    let _f4d6f_span = F4d6fSpan::new("{name}");')


def wrap(source, pattern, name):
    return edit_once(source, pattern, lambda m: f'f4d6f_phase("{name}", || {m[0]})')


def instrument(source):
    bench.require("F4D6F_EVENTS" not in source, "source is already instrumented")
    source = span_after_signature(source, r"pub fn open_at\([^{}]*?\)\s*->\s*Result<Self,\s*WriteFailure>\s*\{", "open")
    source = span_after_signature(source, r"pub fn diagnostic_source\([^{}]*?\)\s*->\s*Result<SourceFile,\s*absoluta_core::Diagnostic>\s*\{", "diagnostic")
    source = within(source, "impl ExperimentalFilePort for BoundPort", "/// Host-provided authority",
                    lambda s: span_after_signature(
                        span_after_signature(
                            s, r"fn read_xlsx\([^{}]*?\)\s*->\s*Result<Vec<u8>,\s*FilePortError>\s*\{", "read"),
                        r"fn write_new\([^{}]*?\)\s*->\s*Result<\(\),\s*FilePortError>\s*\{", "write"))
    source = within(source, "fn append_bytes(", "fn recovered(",
                    lambda s: wrap(s, r"self\.file\.sync_all\(\)", "journal_sync"))
    source = within(source, "fn write_inner(", "fn same_object(",
                    lambda s: wrap(s, r"file\.sync_all\(\)", "stage_sync"))
    source = within(source, "fn reserve_run(", "use absoluta_core::file_project",
                    lambda s: wrap(s, r"file\.sync_all\(\)", "reserve_sync"))
    # Guard before check and keep scope until execute_bound_source returns.
    source = span_after_signature(
        source, r"fn execute_bound_source\([^{}]*?\)\s*->\s*Result<FilePortReport,\s*WriteFailure>\s*\{", "run", dump=True)
    # F5 passes live-AI eligibility through checked() and constructs port_config
    # before choosing the live or ordinary evaluator. These workloads use the
    # ordinary path; do not add spans to the live provider branch.
    source = wrap(source, r"project\.source\.checked\(\s*ai\.is_some\(\)\s*\)", "check")
    source = wrap(source, r"preflight_file_access_with_xlsx\(\s*&checked\s*,\s*capabilities\s*,\s*grants\s*,\s*ceiling\s*,?\s*\)", "preflight")
    source = wrap(source, r"project\.port\(\s*grants\s*,\s*ceiling\s*\)", "admit")
    source = wrap(source, r"run_program_with_file_port\(\s*&checked\s*,\s*host\s*,\s*limits\s*,\s*capabilities\s*,\s*port_config\s*,?\s*\)", "evaluate")
    source = wrap(source, r"port\s*\.verify\(\)\s*\.and_then\(\s*\|\(\)\|\s*port\s*\.inner\s*\.writer\s*\.journal\s*\.seal\(end\)\s*\)", "seal")
    return source + RUST_PROFILE


def parse_phases(stderr, inspect):
    phases = defaultdict(list)
    for line in stderr.splitlines():
        m = re.fullmatch(r"ABS_PROFILE_F4D6F ([a-z_]+) (\d+)", line)
        bench.require(m is not None, f"unexpected diagnostic stderr: {line[:150]}")
        phases[m[1]].append(int(m[2]))
    expected = dict.fromkeys(("open", "diagnostic", "run", "check", "preflight",
                              "admit", "evaluate", "read", "seal", "reserve_sync"), 1)
    expected["journal_sync"] = 3 if inspect else 6
    if not inspect:
        expected.update(write=1, stage_sync=1)
    bench.require({k: len(v) for k, v in phases.items()} == expected,
                  f"missing/unexpected timing spans: { {k: len(v) for k, v in phases.items()} }")
    totals = {name: sum(values) for name, values in phases.items()}
    ev_other = totals["evaluate"] - totals["read"] - totals.get("write", 0)
    prep = sum(totals[k] for k in ("check", "preflight", "admit", "evaluate", "seal"))
    sync = sum(totals.get(k, 0) for k in ("reserve_sync", "journal_sync", "stage_sync"))
    bench.require(ev_other >= 0 and totals["run"] >= prep and totals["run"] >= sync,
                  "inconsistent nested timing")
    return dict(phases), totals | {"evaluate_excluding_file_ports": ev_other,
                                   "run_unattributed": totals["run"] - prep,
                                   "sync_total": sync}


def one(binary, n, inspect, raw):
    rows = bench.corpus(n)
    with tempfile.TemporaryDirectory(prefix="abs-f4d6f-fixture-") as directory:
        root = Path(directory)
        project = root / "project"
        (project / "entrada").mkdir(parents=True)
        (project / "saida").mkdir()
        (project / "entrada/clientes.xlsx").write_bytes(raw)
        (project / "programa.abs").write_text(bench.program("xlsx", inspect), encoding="utf-8", newline="\n")
        init_ms = bench.setup_abs(binary, root)
        command = [str(binary), bench.SOURCE, "-r", "entrada"]
        if not inspect:
            command += ["-w", "saida"]
        result = bench.invoke(command, root)
        bench.require(result["exit"] == 0, f"diagnostic executable exited {result['exit']}: {result['stderr'][:500]}")
        events, totals = parse_phases(result["stderr"], inspect)
        result["stderr"] = ""
        oracle = bench.validate_output(project, "xlsx", rows, raw, result, inspect)
        status = bench.status_abs(binary, root)
        for token in ("Runs: 1/16", "Run #1: sealed-completed", "#1 fs.read: confirmed"):
            bench.require(token in status, f"journal missing {token}")
        if inspect:
            bench.require("fs.write.new" not in status, "inspect recorded a write")
        else:
            bench.require("#2 fs.write.new: confirmed" in status, "write not confirmed")
        return oracle | {"journal_verified": True, "init_ms": init_ms, "wall_ms": result["ms"],
                         "events_ns": events, "totals_ns": totals}


def summary(samples):
    return {"wall_ms": statistics.median(s["wall_ms"] for s in samples),
            "wall_range_ms": [min(s["wall_ms"] for s in samples), max(s["wall_ms"] for s in samples)],
            "phase_ms": {k: statistics.median(s["totals_ns"][k] for s in samples) / 1e6
                         for k in samples[0]["totals_ns"]}}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    if args.output.exists():
        parser.error("output must be a new file")
    report = {"protocol": "F4d.6f-cli-diagnostic-v1", "complete": False, "rounds": ROUNDS,
              "rustc": bench.query(["rustc", "--version"], compare.ROOT),
              "base_commit": bench.query(["git", "rev-parse", "HEAD"], compare.ROOT),
              "fixtures": compare.verify_historical_corpus(), "groups": []}
    original = (compare.ROOT / ADAPTER).read_bytes()
    report["source_sha256"] = bench.sha(original)
    with args.output.open("x", encoding="utf-8") as out:
        try:
            with tempfile.TemporaryDirectory(prefix="abs-f4d6f-") as folder:
                parent = Path(folder)
                snapshot = parent / "snapshot"
                compare.copy_sources(compare.ROOT, snapshot)
                patched = instrument((snapshot / ADAPTER).read_text(encoding="utf-8-sig"))
                (snapshot / ADAPTER).write_text(patched, encoding="utf-8", newline="\n")
                report["instrumented_source_sha256"] = bench.sha((snapshot / ADAPTER).read_bytes())
                binary = compare.build(snapshot, parent / "target")
                report["binary_sha256"] = bench.sha(binary.read_bytes())
                for n in bench.SIZES:
                    raw = bench.input_bytes("xlsx", n)
                    for inspect in (True, False):
                        one(binary, n, inspect, raw)  # valid untimed warmup
                        samples = [one(binary, n, inspect, raw) for _ in range(ROUNDS)]
                        stat = summary(samples)
                        operation = "inspect" if inspect else "filter_to_csv"
                        report["groups"].append({"rows": n, "operation": operation,
                                                 "input_sha256": bench.sha(raw), "samples": samples,
                                                 "summary": stat})
                        phases = " ".join(f"{k}={v:.3f}" for k, v in stat["phase_ms"].items())
                        print(f"CLI_PROFILE rows={n} operation={operation} wall={stat['wall_ms']:.3f} ms {phases}", flush=True)
                bench.require((compare.ROOT / ADAPTER).read_bytes() == original, "checkout adapter changed")
                report["complete"] = True
        finally:
            json.dump(report, out, indent=2, ensure_ascii=False)
            out.write("\n")
    print(f"Report: {args.output}")


if __name__ == "__main__":
    main()
