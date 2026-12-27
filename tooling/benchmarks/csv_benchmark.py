"""F4c.5: reproducible process-to-process CSV comparison, Python >=3.10.

Synthetic fixtures only; no network, install, build, user data, replay,
or production source changes. Benchmark output must be a new JSON file.
"""
import argparse
import csv
import hashlib
import importlib.metadata
import importlib.util
import io
import json
import os
import platform
import random
import re
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from csv_worker import HEADER, typed_csv
from data_reference import rows

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
WORKER = HERE / "csv_worker.py"
SIZES = (100, 1000, 10000)
SEED = 20261227
SOURCE = "project/programa.abs"
INPUT = "entrada/clientes.csv"
OUTPUT = "saida/ativos.csv"
PROGRAM = '''read clientes from: "entrada/clientes.csv" columns:
    text id
    text nome
    bool ativo
    int centavos

ativos = filter clientes where ativo == true
save ativos to: "saida/ativos.csv"
'''
THREAD_ENV = {key: "1" for key in ("OMP_NUM_THREADS", "OPENBLAS_NUM_THREADS",
                                   "MKL_NUM_THREADS", "NUMEXPR_NUM_THREADS",
                                   "POLARS_MAX_THREADS")}
MODULES = ("pandas", "polars", "duckdb", "pyarrow")
TIMEOUT = 90
MIB = 1024 * 1024
DIAGNOSTIC = re.compile(r"ABS-[A-Z]+-\d+")


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def csv_bytes(records):
    stream = io.StringIO(newline="")
    writer = csv.writer(stream, lineterminator="\n")
    writer.writerow(HEADER)
    writer.writerows(records)
    return stream.getvalue().encode("utf-8")


def corpus(n):
    records = list(rows(n))
    selected = [r for r in records if r[2] == "true"]
    # Oracle from the generator, not an output of any engine.
    expected = [[i, name, True, int(cents)] for i, name, _, cents in selected]
    return csv_bytes(records), csv_bytes(selected), expected


def digest(records):
    h = hashlib.sha256()
    for record in records:
        h.update(json.dumps(record, ensure_ascii=False,
                            separators=(",", ":")).encode("utf-8") + b"\n")
    return h.hexdigest()


def query(args, cwd=ROOT):
    try:
        p = subprocess.run(args, cwd=cwd, capture_output=True, text=True,
                           encoding="utf-8", errors="replace", timeout=15)
        return p.stdout.strip() if p.returncode == 0 else None
    except (OSError, subprocess.TimeoutExpired):
        return None


def fs_type(directory):
    if sys.platform.startswith("linux"):
        return query(["findmnt", "-T", str(directory), "-no", "FSTYPE"])
    if os.name == "nt":
        try:
            import ctypes
            path = Path(directory).resolve()
            fs = ctypes.create_unicode_buffer(256)
            ok = ctypes.windll.kernel32.GetVolumeInformationW(
                ctypes.c_wchar_p(path.anchor), None, 0, None, None,
                None, fs, len(fs))
            return fs.value if ok else None
        except (OSError, ValueError):
            return None
    return None


def environment(directory, binary):
    cpu = platform.processor() or None
    if sys.platform.startswith("linux"):
        try:
            cpu = next(line.split(":", 1)[1].strip()
                       for line in Path("/proc/cpuinfo").read_text().splitlines()
                       if line.startswith("model name"))
        except (OSError, StopIteration):
            pass
    ram = None
    if importlib.util.find_spec("psutil"):
        import psutil
        ram = psutil.virtual_memory().total
    return {
        "os": platform.platform(), "architecture": platform.machine(),
        "cpu": cpu, "logical_cpus": os.cpu_count(), "ram_bytes": ram,
        "filesystem": fs_type(directory), "python": platform.python_version(),
        "rustc": query(["rustc", "--version"]),
        "cargo": query(["cargo", "--version"]),
        "git_commit": query(["git", "rev-parse", "HEAD"]),
        "git_status_short": query(["git", "status", "--short"]),
        "absoluta_version": query([str(binary), "--version"]) if binary else None,
        "absoluta_binary_sha256": sha(binary.read_bytes()) if binary else None,
        "absoluta_expected_profile": "release / experimental-files" if binary else None,
        "profile_proof": "operator build command; binary hash recorded" if binary else None,
        "generator_sha256": sha((HERE / "data_reference.py").read_bytes()),
        "worker_sha256": sha(WORKER.read_bytes()),
        "harness_sha256": sha(Path(__file__).read_bytes()),
        "thread_environment": THREAD_ENV,
    }


def invoke(command, cwd):
    start = time.perf_counter_ns()
    p = subprocess.run(command, cwd=cwd, env={**os.environ, **THREAD_ENV},
                       capture_output=True, timeout=TIMEOUT, check=False)
    elapsed = (time.perf_counter_ns() - start) / 1e6
    return {"exit": p.returncode, "ms": elapsed,
            "stdout": p.stdout.decode("utf-8", errors="replace"),
            "stderr": p.stderr.decode("utf-8", errors="replace")}


def tree_rss_sample(root, psutil_module):
    """Sample root + descendants; shared pages may be counted repeatedly.

    A Windows venv can start a redirector process and a Python child.
    Sampling only the parent can miss essentially all Python memory.
    Skip incomplete samples rather than reporting an inaccessible tree as 0.
    """
    try:
        processes = [root, *root.children(recursive=True)]
        seen = set()
        rss_values = []
        for process in processes:
            if process.pid in seen:
                continue
            seen.add(process.pid)
            rss = process.memory_info().rss
            if rss <= 0:
                return None
            rss_values.append(rss)
        return sum(rss_values), rss_values[0], len(rss_values)
    except (psutil_module.NoSuchProcess, psutil_module.AccessDenied):
        return None


def sampled_memory(command, cwd):
    """Untimed pass, sampled sum of process-tree RSS, not unique/peak memory."""
    import psutil

    with tempfile.TemporaryFile() as stdout, tempfile.TemporaryFile() as stderr:
        p = subprocess.Popen(command, cwd=cwd, env={**os.environ, **THREAD_ENV},
                             stdout=stdout, stderr=stderr)
        tree_measurements = []
        root_measurements = []
        process_counts = []
        observations_ns = []
        incomplete = 0
        start = time.monotonic()
        try:
            try:
                proc = psutil.Process(p.pid)
            except psutil.NoSuchProcess:
                proc = None
            while proc is not None and p.poll() is None:
                if time.monotonic() - start > TIMEOUT:
                    raise subprocess.TimeoutExpired(command, TIMEOUT)
                snapshot = tree_rss_sample(proc, psutil)
                if snapshot is not None:
                    total, root_rss, count = snapshot
                    tree_measurements.append(total)
                    root_measurements.append(root_rss)
                    process_counts.append(count)
                    observations_ns.append(time.perf_counter_ns())
                else:
                    incomplete += 1
                time.sleep(0.002)
            p.wait(timeout=5)
        finally:
            if p.poll() is None:
                p.kill()
                p.wait()
        stdout.seek(0)
        stderr.seek(0)
        gaps_ms = [(b - a) / 1e6 for a, b in zip(observations_ns, observations_ns[1:])]
        return {"exit": p.returncode, "ms": None,
                "stdout": stdout.read().decode("utf-8", errors="replace"),
                "stderr": stderr.read().decode("utf-8", errors="replace"),
                "sampled_tree_rss_peak_bytes": max(tree_measurements, default=None),
                "sampled_root_rss_peak_bytes": max(root_measurements, default=None),
                "max_observed_processes": max(process_counts, default=None),
                "rss_samples": len(tree_measurements),
                "rss_incomplete_samples": incomplete,
                "rss_poll_sleep_ms": 2,
                "rss_observed_max_gap_ms": max(gaps_ms, default=None)}


def fixture(root, raw, existing=None):
    project = root / "project"
    (project / "entrada").mkdir(parents=True)
    (project / "saida").mkdir()
    (project / INPUT).write_bytes(raw)
    (project / "programa.abs").write_text(PROGRAM, encoding="utf-8", newline="\n")
    if existing is not None:
        (project / OUTPUT).write_bytes(existing)
    return project


def command_for(engine, binary, root, project, deny=False):
    if engine == "absoluta":
        cmd = [str(binary), SOURCE, "-r", "entrada"]
        if not deny:
            cmd += ["-w", "saida"]
        return cmd, root
    return [sys.executable, "-B", str(WORKER), engine], project


def setup_abs(binary, root):
    result = invoke([str(binary), "files", "init", SOURCE], root)
    require(result["exit"] == 0 and not result["stderr"], "journal init failed: " + result["stderr"])
    return result["ms"]


def status_abs(binary, root):
    result = invoke([str(binary), "files", "status", SOURCE], root)
    require(result["exit"] == 0 and not result["stderr"], "journal status failed")
    return result["stdout"]


def one(engine, binary, raw, expected_bytes, expected, memory=False):
    with tempfile.TemporaryDirectory(prefix="absoluta-f4c5-") as folder:
        root = Path(folder)
        project = fixture(root, raw)
        target = project / OUTPUT
        setup_ms = setup_abs(binary, root) if engine == "absoluta" else None
        cmd, cwd = command_for(engine, binary, root, project)
        result = sampled_memory(cmd, cwd) if memory else invoke(cmd, cwd)
        require(result["exit"] == 0 and not result["stderr"] and not result["stdout"],
                f"exit={result['exit']}: {result['stderr'][:2000]} {result['stdout'][:500]}")
        require(target.is_file(), "output missing")
        actual = typed_csv(target)
        require(actual == expected, "typed rows differ from generator oracle")
        require((project / INPUT).read_bytes() == raw, "input modified")
        saved = target.read_bytes()
        if engine == "absoluta":
            require(saved == expected_bytes, "Absoluta output bytes differ")
            status = status_abs(binary, root)
            for token in ("Runs: 1/16", "Run #1: sealed-completed",
                          "#1 fs.read: confirmed", "#2 fs.write.new: confirmed"):
                require(token in status, "journal missing " + token)
            result["journal_verified"] = True
        result.update(setup_ms=setup_ms, rows=len(actual),
                      digest=digest(actual), output_sha256=sha(saved),
                      output_bytes=len(saved))
        del result["stdout"], result["stderr"]
        return result


def probe_cases():
    header = b"id,nome,ativo,centavos\n"
    return [
        ("header_only", header, None, False),
        ("all_inactive", header + b"0001,Ana,false,1\n", None, False),
        ("wrong_header", b"id,nome,ativo,valor\n0001,Ana,true,1\n", None, False),
        ("duplicate_header", b"id,id,ativo,centavos\n0001,Ana,true,1\n", None, False),
        ("missing_field", header + b"0001,Ana,true\n", None, False),
        ("invalid_bool", header + b"0001,Ana,maybe,1\n", None, False),
        ("invalid_int_in_unselected_row", header + b"0001,Ana,true,1\n0002,Joao,false,no\n", None, False),
        ("invalid_utf8", header + b"0001,\xff,true,1\n", None, False),
        ("bare_quote", header + b'0001,A"na,true,1\n', None, False),
        ("unclosed_quote", header + b'0001,"Ana,true,1\n', None, False),
        ("formula_text", header + b"0001,=1+1,true,1\n", None, False),
        ("row_limit", corpus(10001)[0], None, False),
        ("input_byte_limit", header + b"0001," + b"a" * MIB + b",true,1\n", None, False),
        ("field_byte_limit", header + b"0001," + b"a" * (64 * 1024 + 1) + b",true,1\n", None, False),
        ("existing_destination", corpus(3)[0], b"sentinel -- do not overwrite\n", False),
        ("missing_write_grant", corpus(3)[0], None, True),
    ]


def probe(engine, binary, case):
    name, raw, existing, deny = case
    if deny and engine != "absoluta":
        return {"outcome": "not_applicable", "reason": "no comparable grant interface"}
    with tempfile.TemporaryDirectory(prefix="absoluta-f4c5-probe-") as folder:
        root = Path(folder)
        project = fixture(root, raw, existing)
        if engine == "absoluta":
            setup_abs(binary, root)
        cmd, cwd = command_for(engine, binary, root, project, deny=deny)
        result = invoke(cmd, cwd)
        target = project / OUTPUT
        data = target.read_bytes() if target.is_file() else None
        destination = ("absent" if data is None else "preserved"
                       if existing is not None and data == existing else "overwritten"
                       if existing is not None else "created")
        output_rows, output_hash = None, None
        output_issue = None
        if data is not None and destination != "preserved":
            try:
                records = typed_csv(target)
                output_rows, output_hash = len(records), digest(records)
            except (ValueError, csv.Error, UnicodeError) as error:
                output_issue = type(error).__name__
        outcome = "rejected" if result["exit"] != 0 else "accepted"
        positive = name in ("header_only", "all_inactive")
        if positive:
            outcome = ("correct_empty" if result["exit"] == 0
                       and output_rows == 0 and output_hash == digest([])
                       else "incorrect_empty")
        observation = {
            "outcome": outcome, "exit": result["exit"],
            "diagnostics": DIAGNOSTIC.findall(result["stderr"]),
            "stderr_tail": result["stderr"][-1200:],
            "stdout_tail": result["stdout"][-400:],
            "destination": destination, "input_preserved": (project / INPUT).read_bytes() == raw,
            "output_rows": output_rows, "output_digest": output_hash,
            "output_parse_issue": output_issue,
        }
        if engine == "absoluta":
            journal = status_abs(binary, root)
            observation["journal"] = journal
            if positive:
                observation["contract_ok"] = (
                    outcome == "correct_empty" and data == csv_bytes([])
                    and observation["input_preserved"]
                    and "Runs: 1/16" in journal and "Run #1: sealed-completed" in journal
                    and "#1 fs.read: confirmed" in journal and "#2 fs.write.new: confirmed" in journal
                )
            else:
                expected_dest = "preserved" if existing is not None else "absent"
                expected_diag = ("ABS-CAP-001" if deny else "ABS-RUN-003"
                                 if name.endswith("_limit") else "ABS-RUN-008")
                history_ok = ("Runs: 0/16" in journal if deny else
                              "Runs: 1/16" in journal and "Run #1: sealed-stopped" in journal)
                write_ok = ("#2 fs.write.new: failed-known" in journal
                            if existing is not None else "fs.write.new" not in journal)
                observation["contract_ok"] = (
                    outcome == "rejected" and destination == expected_dest
                    and observation["input_preserved"]
                    and result["exit"] == (4 if deny else 3)
                    and expected_diag in observation["diagnostics"]
                    and history_ok and write_ok and not result["stdout"]
                )
        return observation


def aggregate(samples):
    times = [s["ms"] for s in samples]
    return {"n": len(times), "median_ms": statistics.median(times),
            "min_ms": min(times), "max_ms": max(times),
            "journal_init_median_ms": statistics.median(s["setup_ms"] for s in samples)
            if samples[0]["setup_ms"] is not None else None}


def engine_versions(binary):
    result = {"stdlib": platform.python_version()}
    if binary:
        result["absoluta"] = query([str(binary), "--version"])
    for module in MODULES:
        if importlib.util.find_spec(module):
            result[module] = importlib.metadata.version(module)
        else:
            result[module] = None
    return result


def eligible_for_probes(benchmark, engine):
    return bool(benchmark) and all(
        entry["results"][engine]["valid"] for entry in benchmark
    )


def execute(args, report):
    binary = Path(args.absoluta).resolve(strict=True) if args.absoluta else None
    versions = engine_versions(binary)
    report["environment"] = environment(tempfile.gettempdir(), binary)
    report["versions"] = versions
    engines = [name for name, version in versions.items() if version is not None]
    if binary:
        require("absoluta" in engines, "cannot read Absoluta version")
    report["engines"] = engines
    report["missing_optional"] = [m for m in MODULES if versions[m] is None]
    report["missing_required"] = report["missing_optional"] if args.require_all else []
    report["mode"] = "full" if binary else "references_only"
    report["memory_method"] = ("separate execution, sampled sum of process-tree RSS; shared pages may be double-counted"
                               if args.memory and importlib.util.find_spec("psutil")
                               else None)
    report["sizes"] = args.sizes
    report["warmups"] = args.warmups
    report["repetitions"] = args.reps
    report["seed"] = SEED
    report["timing"] = "end-to-end child process; fixture, journal init, validation outside timer"
    report["limitations"] = [
        "Different operational guarantees; only Absoluta has its grants and journal.",
        "Python startup and imports are included; no attempt to compare raw codec speed.",
        "References use explicit types and reject nulls, but native parsing and writing, not an emulated Absoluta security layer.",
        "Tree RSS sampled in a separate run (root + descendants, not unique memory); missing samples are null, not zero.",
        "Polars pool size verified; options selected from installed signature.",
        "Filesystem cache not flushed; one thread requested for reference engines.",
    ]
    if report["missing_required"]:
        raise RuntimeError(f"required reference engines absent: {report['missing_required']}")
    rng = random.Random(SEED)
    errors = report["errors"]
    for size in args.sizes:
        raw, expected_bytes, expected = corpus(size)
        entry = {"input_rows": size, "input_bytes": len(raw), "input_cells": size * len(HEADER),
                 "input_sha256": sha(raw), "expected_rows": len(expected),
                 "expected_digest": digest(expected), "expected_absoluta_output_sha256": sha(expected_bytes),
                 "results": {engine: {"samples": [], "warmups_ok": 0, "errors": []} for engine in engines}}
        report["benchmark"].append(entry)
        require(size <= 10000 and len(raw) <= MIB and len(expected_bytes) <= MIB,
                "timed corpus exceeds CSV limits")
        for round_index in range(args.warmups + args.reps):
            order = engines.copy()
            rng.shuffle(order)
            for engine in order:
                item = entry["results"][engine]
                if item["errors"]:
                    continue  # excluded explicitly; never retry a failed operation
                try:
                    result = one(engine, binary, raw, expected_bytes, expected)
                    if round_index < args.warmups:
                        item["warmups_ok"] += 1
                    else:
                        item["samples"].append(result)
                except (OSError, ValueError, RuntimeError, subprocess.TimeoutExpired, csv.Error) as error:
                    msg = f"{engine}/{size}/round {round_index}: {error}"
                    item["errors"].append(msg)
                    errors.append(msg)
        for engine, item in entry["results"].items():
            if not item["errors"] and len(item["samples"]) == args.reps:
                item["summary"] = aggregate(item["samples"])
                item["valid"] = True
                print(f"{size:5} {engine:9} {item['summary']['median_ms']:9.3f} ms "
                      f"({args.reps} valid)", flush=True)
                if report["memory_method"]:
                    try:
                        item["memory"] = one(engine, binary, raw, expected_bytes, expected, memory=True)
                    except Exception as error:
                        item["memory"] = {"error": str(error), "sampled_tree_rss_peak_bytes": None}
                else:
                    item["memory"] = None
            else:
                item["valid"] = False
                item["summary"] = None
                print(f"{size:5} {engine:9} INVALID: {item['errors']}", flush=True)
    # A negative result from an unusable worker is NOT evidence that
    # its CSV parser rejected data. Keep that distinction in the report.
    valid_engines = {engine for engine in engines
                     if eligible_for_probes(report["benchmark"], engine)}
    for case in probe_cases():
        name = case[0]
        outcomes = {}
        report["probes"][name] = outcomes
        for engine in engines:
            if engine not in valid_engines:
                outcomes[engine] = {"outcome": "not_measured", "reason": "positive benchmark failed"}
                continue
            try:
                result = probe(engine, binary, case)
                outcomes[engine] = result
                if engine == "absoluta" and not result["contract_ok"]:
                    errors.append(f"Absoluta probe {name}: unexpected contract outcome")
            except Exception as error:
                outcomes[engine] = {"outcome": "harness_error", "error": str(error)}
                errors.append(f"{engine} probe {name}: {error}")
        print(f"probe {name}: " + ", ".join(f"{e}={v['outcome']}" for e,v in outcomes.items()), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--absoluta", help="explicit release experimental executable")
    mode.add_argument("--references-only", action="store_true", help="reference harness verification only")
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--sizes", nargs="+", type=int, default=list(SIZES))
    parser.add_argument("--warmups", type=int, default=2)
    parser.add_argument("--reps", type=int, default=7)
    parser.add_argument("--require-all", action="store_true")
    parser.add_argument("--memory", action="store_true", help="separate sampled process-tree RSS pass (optional psutil)")
    args = parser.parse_args()
    if (not args.sizes or any(n < 1 or n > 10000 for n in args.sizes)
            or len(set(args.sizes)) != len(args.sizes) or args.warmups < 0 or args.reps < 1):
        parser.error("unique sizes in 1..10000, nonnegative warmups, positive reps required")
    if args.output.suffix.lower() != ".json" or args.output.exists():
        parser.error("output must be a new .json file")
    report = {"schema_version": 2, "benchmark": [], "probes": {}, "errors": []}
    # Reserve the explicit report path and save even on a failed benchmark.
    # No existing file is truncated; output directory must already exist.
    with args.output.open("x", encoding="utf-8") as stream:
        try:
            execute(args, report)
        except Exception as error:
            report["errors"].append(f"fatal: {type(error).__name__}: {error}")
        report["status"] = "failed" if report["errors"] else "observations_complete"
        json.dump(report, stream, indent=2, ensure_ascii=False)
        stream.write("\n")
    print(f"{report['status']}: {args.output}", flush=True)
    for error in report["errors"]:
        print(error, file=sys.stderr)
    return 1 if report["errors"] else 0


if __name__ == "__main__":
    raise SystemExit(main())
