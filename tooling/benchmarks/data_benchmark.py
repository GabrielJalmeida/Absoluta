"""F4d.5a: bounded, typed synthetic JSON/XLSX conversion and inspect.

Reuses F4c.5 process isolation, timer and process-tree RSS sampler.
No installs/network, no real user data, no production file access.
"""
import argparse
import csv
import importlib.metadata
import io
import json
import os
import platform
import random
import statistics
import sys
import tempfile
from pathlib import Path

from csv_benchmark import (
    digest, fs_type, invoke, query, require, sampled_memory, setup_abs,
    sha, status_abs, THREAD_ENV, SOURCE,
)
from data_worker import HEADER

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FIXTURES = ROOT / "tooling/xlsx-poc/tests/fixtures/physical"
WORKER = HERE / "data_worker.py"
SIZES = (100, 1000, 10000)
ENGINES = {"json": ("absoluta", "stdlib-json"),
           "xlsx": ("absoluta", "openpyxl", "pandas-openpyxl", "calamine")}
PACKAGES = ("openpyxl", "pandas", "python-calamine", "psutil")
SEED = 20261227
LIMIT = 1024 * 1024


def corpus(n):
    return [[f"{i:05d}", "João & Ana", 20 + i % 70, i % 2 == 1] for i in range(1, n + 1)]


def csv_bytes(rows):
    stream = io.StringIO(newline="")
    writer = csv.writer(stream, lineterminator="\n")
    writer.writerow(HEADER)
    writer.writerows((i, name, age, "true" if active else "false")
                     for i, name, age, active in rows)
    return stream.getvalue().encode("utf-8")


def input_bytes(fmt, n):
    rows = corpus(n)
    if fmt == "json":
        raw = json.dumps([dict(zip(HEADER, row)) for row in rows], ensure_ascii=False,
                         separators=(",", ":")).encode("utf-8")
    elif fmt == "csv":
        raw = csv_bytes(rows)
    elif fmt == "xlsx":
        raw = (FIXTURES / f"writer_{n}.xlsx").read_bytes()
    else:
        raise ValueError("unknown format")
    require(len(raw) <= LIMIT, "fixture exceeds input budget")
    return raw


def program(fmt, inspect):
    source = f'"entrada/clientes.{fmt}"'
    sheet = ' sheet: "Clientes"' if fmt == "xlsx" else ""
    if inspect:
        return f"inspect clientes from: {source}{sheet}\nshow clientes columns\nshow clientes\n"
    return (f"read clientes from: {source}{sheet} columns:\n"
            "    text id\n    text nome\n    int idade\n    bool ativo\n"
            "ativos = filter clientes where ativo == true\n"
            'save ativos to: "saida/ativos.csv"\n')


def preview(fmt, rows):
    def quote(value):
        return json.dumps(value, ensure_ascii=False)
    lines = [json.dumps(list(HEADER), ensure_ascii=False),
             "\t".join(map(quote, HEADER))]
    for i, name, age, active in rows[:10]:
        b = "true" if active else "false"
        values = (quote(i), quote(name), quote(str(age)) if fmt == "csv" else str(age),
                  quote(b) if fmt == "csv" else b)
        lines.append("\t".join(values))
    lines.append(f"Rows: {len(rows)} (showing {min(10, len(rows))})")
    return "\n".join(lines) + "\n"


def read_result(path):
    with path.open(encoding="utf-8", newline="") as file:
        reader = csv.reader(file, strict=True)
        require(tuple(next(reader, ())) == HEADER, "output header differs")
        result = []
        for ident, name, age, active in reader:
            require(active in ("true", "false"), "bad boolean encoding")
            value = int(age)
            require(str(value) == age, "non-canonical integer")
            result.append([ident, name, value, active == "true"])
        return result


def validate_output(project, fmt, rows, raw, result, inspect):
    require(result["exit"] == 0 and not result["stderr"],
            f"execution failed: {result['exit']} {result['stderr'][:1200]}")
    require((project / "entrada" / f"clientes.{fmt}").read_bytes() == raw,
            "input bytes modified")
    target = project / "saida/ativos.csv"
    if inspect:
        expected = preview(fmt, rows)
        require(result["stdout"].replace("\r\n", "\n") == expected, "preview differs")
        require(not any((project / "saida").iterdir()), "inspect wrote output")
        return {"rows": len(rows), "preview_sha256": sha(expected.encode("utf-8"))}
    require(not result["stdout"], "unexpected console output")
    expected = [row for row in rows if row[3]]
    require(target.is_file(), "output missing")
    actual = read_result(target)
    require(actual == expected, "typed output differs from oracle")
    raw_output = target.read_bytes()
    require(raw_output == csv_bytes(expected), "output bytes differ from oracle")
    return {"rows": len(actual), "digest": digest(actual),
            "output_sha256": sha(raw_output), "output_bytes": len(raw_output)}


def one(engine, binary, fmt, n, raw, inspect=False, memory=False):
    rows = corpus(n)
    with tempfile.TemporaryDirectory(prefix="absoluta-f4d5-") as directory:
        root = Path(directory)
        project = root / "project"
        (project / "entrada").mkdir(parents=True)
        (project / "saida").mkdir()
        (project / "entrada" / f"clientes.{fmt}").write_bytes(raw)
        (project / "programa.abs").write_text(program(fmt, inspect), encoding="utf-8", newline="\n")
        if engine == "absoluta":
            init_ms = setup_abs(binary, root)
            command = [str(binary), SOURCE, "-r", "entrada"]
            if not inspect:
                command += ["-w", "saida"]
            cwd = root
        else:
            init_ms = None
            command = [sys.executable, "-B", str(WORKER), engine, fmt]
            cwd = project
        result = (sampled_memory if memory else invoke)(command, cwd)
        result.update(validate_output(project, fmt, rows, raw, result, inspect))
        if engine == "absoluta":
            status = status_abs(binary, root)
            for token in ("Runs: 1/16", "Run #1: sealed-completed", "#1 fs.read: confirmed"):
                require(token in status, "journal missing " + token)
            if inspect:
                require("fs.write.new" not in status, "inspect recorded file write")
            else:
                require("#2 fs.write.new: confirmed" in status, "save not confirmed")
        result.update(journal_verified=engine == "absoluta", journal_init_ms=init_ms)
        del result["stdout"], result["stderr"]
        return result


def rejection_probe(binary, fmt, raw, inspect=False):
    """Known malformed synthetic input must not publish or print a preview."""
    with tempfile.TemporaryDirectory(prefix="absoluta-f4d5-probe-") as directory:
        root = Path(directory)
        project = root / "project"
        (project / "entrada").mkdir(parents=True)
        (project / "saida").mkdir()
        source = project / "entrada" / f"clientes.{fmt}"
        source.write_bytes(raw)
        (project / "programa.abs").write_text(program(fmt, inspect), encoding="utf-8", newline="\n")
        setup_abs(binary, root)
        command = [str(binary), SOURCE, "-r", "entrada"]
        if not inspect:
            command += ["-w", "saida"]
        result = invoke(command, root)
        require(result["exit"] == 3 and "ABS-RUN-008" in result["stderr"]
                and not result["stdout"], "malformed data not rejected as expected")
        require(source.read_bytes() == raw and not any((project / "saida").iterdir()),
                "malformed input changed files")
        status = status_abs(binary, root)
        require("Runs: 1/16" in status and "Run #1: sealed-stopped" in status
                and "#1 fs.read: confirmed" in status and "fs.write.new" not in status,
                "malformed data journal differs")
        return {"format": fmt, "operation": "inspect" if inspect else "filter_to_csv",
                "input_sha256": sha(raw), "exit": 3, "diagnostic": "ABS-RUN-008",
                "input_preserved": True, "no_output": True, "journal_verified": True}


def negative_probes(binary):
    # Duplicate field in a final record (after ten preview rows and all
    # earlier valid entries); suffix in physically bounded XLSX stream.
    valid = input_bytes("json", 100)
    invalid_json = valid[:-1] + b',{"id":"00999","id":"00998","nome":"Ana","idade":20,"ativo":false}]'
    invalid_xlsx = (FIXTURES / "suffix.xlsx").read_bytes()
    return [rejection_probe(binary, fmt, raw, inspect)
            for fmt, raw in (("json", invalid_json), ("xlsx", invalid_xlsx))
            for inspect in (False, True)]


def measured_group(engine, binary, fmt, n, raw, inspect, repetitions, memory):
    one(engine, binary, fmt, n, raw, inspect)  # warm-up must also pass oracle
    samples = [one(engine, binary, fmt, n, raw, inspect) for _ in range(repetitions)]
    rss = one(engine, binary, fmt, n, raw, inspect, True) if memory else None
    return {"engine": engine, "format": fmt, "operation": "inspect" if inspect else "filter_to_csv",
            "input_rows": n, "input_bytes": len(raw), "input_sha256": sha(raw),
            "warmups": 1, "median_ms": statistics.median(s["ms"] for s in samples),
            "samples": samples, "memory": rss}


def versions():
    values = {}
    for name in PACKAGES:
        try:
            values[name] = importlib.metadata.version(name)
        except importlib.metadata.PackageNotFoundError:
            values[name] = None
    return values


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--absoluta", type=Path)
    parser.add_argument("--references-only", action="store_true")
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--memory", action="store_true")
    parser.add_argument("--repetitions", type=int, default=7)
    parser.add_argument("--require-all", action="store_true")
    args = parser.parse_args()
    if args.references_only == bool(args.absoluta):
        parser.error("choose exactly one of --absoluta and --references-only")
    if not 1 <= args.repetitions <= 15 or args.output.exists():
        parser.error("repetitions must be 1..15 and output must be new")
    binary = args.absoluta.resolve(strict=True) if args.absoluta else None
    packages = versions()
    missing = [p for p in PACKAGES if packages[p] is None and (p != "psutil" or args.memory)]
    if args.require_all and missing:
        parser.error("unavailable packages: " + ", ".join(missing))
    if args.memory and not packages["psutil"]:
        parser.error("--memory needs psutil")
    required = {"openpyxl": ("openpyxl",), "pandas-openpyxl": ("pandas", "openpyxl"),
                "calamine": ("python-calamine",)}
    ram_bytes = None
    if packages["psutil"]:
        import psutil
        ram_bytes = psutil.virtual_memory().total
    groups, skipped = [], []
    for n in SIZES:
        tasks = [(e, fmt, n, False) for fmt, engines in ENGINES.items() for e in engines]
        tasks += [("absoluta", fmt, n, True) for fmt in ("csv", "json", "xlsx")]
        random.Random(SEED + n).shuffle(tasks)
        groups.extend(tasks)
    report = {
        "protocol": "F4d.5a-v1", "seed": SEED, "repetitions": args.repetitions,
        "reference_only": args.references_only, "memory_requested": args.memory,
        "os": platform.platform(), "architecture": platform.machine(),
        "cpu": platform.processor(), "logical_cpus": os.cpu_count(), "ram_bytes": ram_bytes,
        "filesystem": fs_type(tempfile.gettempdir()), "python": platform.python_version(),
        "packages": packages, "thread_environment": THREAD_ENV,
        "git_commit": query(["git", "rev-parse", "HEAD"], ROOT),
        "git_status_short": query(["git", "status", "--short"], ROOT),
        "binary_sha256": sha(binary.read_bytes()) if binary else None,
        "binary_version": query([str(binary), "--version"], ROOT) if binary else None,
        "rustc": query(["rustc", "--version"], ROOT),
        "harness_sha256": sha(Path(__file__).read_bytes()),
        "worker_sha256": sha(WORKER.read_bytes()),
        "shared_harness_sha256": sha((HERE / "csv_benchmark.py").read_bytes()),
        "results": [], "probes": [], "skipped": skipped, "complete": False,
    }
    # Write exclusively: every failure preserves the partial evidence with complete=false.
    with args.output.open("x", encoding="utf-8") as file:
        try:
            if binary:
                report["probes"] = negative_probes(binary)
                print("PASS: 4 malformed-document probes; no output, input intact, sealed journal", flush=True)
            for engine, fmt, n, inspect in groups:
                if (engine == "absoluta" and not binary) or any(
                        not packages[p] for p in required.get(engine, ())):
                    skipped.append({"engine": engine, "format": fmt, "rows": n, "inspect": inspect})
                    continue
                raw = input_bytes(fmt, n)
                group = measured_group(engine, binary, fmt, n, raw, inspect, args.repetitions, args.memory)
                report["results"].append(group)
                print(f"{n:5} {fmt:4} {group['operation']:13} {engine:15} "
                      f"{group['median_ms']:9.3f} ms ({args.repetitions} valid)", flush=True)
            report["complete"] = not skipped
        except Exception as exc:
            report["error"] = f"{type(exc).__name__}: {exc}"
            raise
        finally:
            json.dump(report, file, ensure_ascii=False, indent=2)
    print("Report:", args.output)


if __name__ == "__main__":
    main()
