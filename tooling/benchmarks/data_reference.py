"""Synthetic reference experiment; optional pandas/pyarrow, Python >=3.10.

Run: python tooling/benchmarks/data_reference.py > reference.json
No network, project datasets, Rust build or runtime dependency.
"""
import argparse
import csv
import hashlib
import importlib.util
import io
import json
import os
import platform
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HEADER = ["id", "nome", "ativo", "centavos"]

def rows(n):
    for i in range(n):
        name = ("NA", "", "João", 'Ana, "Maria"', "linha\nseguinte")[i % 5]
        yield [f"{i:07d}", name, "true" if i % 3 != 0 else "false", str(i - 50)]

def digest(records):
    h = hashlib.sha256()
    count = 0
    for r in records:
        h.update(json.dumps(r, ensure_ascii=False, separators=(",", ":")).encode("utf-8"))
        h.update(b"\n")
        count += 1
    return count, h.hexdigest()

def worker(engine, source, target):
    t0 = time.perf_counter()
    if engine == "pandas":
        import pandas as pd
        version = pd.__version__
    elif engine == "arrow":
        import pyarrow as pa
        import pyarrow.csv as ac
        version = pa.__version__
        pa.set_cpu_count(1)
    else:
        version = platform.python_version()
    t1 = time.perf_counter()
    if engine == "pandas":
        data = pd.read_csv(source, dtype={"id": str, "nome": str, "ativo": bool,
                                        "centavos": "int64"},
                           keep_default_na=False, true_values=["true"], false_values=["false"])
    elif engine == "arrow":
        data = ac.read_csv(source, read_options=ac.ReadOptions(use_threads=False),
                           parse_options=ac.ParseOptions(newlines_in_values=True),
                           convert_options=ac.ConvertOptions(
                               column_types={"id": pa.string(), "nome": pa.string(),
                                             "ativo": pa.bool_(), "centavos": pa.int64()},
                               null_values=[], true_values=["true"], false_values=["false"],
                               strings_can_be_null=False))
    else:
        with open(source, newline="", encoding="utf-8") as f:
            reader = csv.reader(f, strict=True)
            if next(reader) != HEADER:
                raise ValueError("header")
            data = []
            for r in reader:
                ident, name, active, cents = r
                if active not in ("true", "false"):
                    raise ValueError("bool")
                number = int(cents)
                if not -(2**63) <= number < 2**63:
                    raise ValueError("i64")
                data.append((ident, name, active == "true", number))
    t2 = time.perf_counter()
    if engine == "pandas":
        selected = data.loc[data["ativo"]].copy()
    elif engine == "arrow":
        selected = data.filter(data["ativo"])
    else:
        selected = [r for r in data if r[2]]
    t3 = time.perf_counter()
    if engine == "pandas":
        selected["ativo"] = selected["ativo"].map({True: "true", False: "false"})
        selected.to_csv(target, index=False, lineterminator="\n")
    elif engine == "arrow":
        ac.write_csv(selected, target)
    else:
        with open(target, "w", newline="", encoding="utf-8") as f:
            w = csv.writer(f, lineterminator="\n")
            w.writerow(HEADER)
            w.writerows((i, n, "true" if a else "false", c) for i,n,a,c in selected)
    t4 = time.perf_counter()
    # Peak includes Python and imports; measurement excludes semantic digest below.
    try:
        import resource
        rss = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
        peak_mib = rss / (1024**2 if sys.platform == "darwin" else 1024)
    except ImportError:
        peak_mib = None
    with open(target, newline="", encoding="utf-8") as f:
        reader = csv.reader(f, strict=True)
        if next(reader) != HEADER:
            raise ValueError("output header")
        count, signature = digest(reader)
    return dict(version=version, import_ms=(t1-t0)*1000, read_ms=(t2-t1)*1000,
                filter_ms=(t3-t2)*1000, write_ms=(t4-t3)*1000,
                pipeline_ms=(t4-t1)*1000, peak_mib=peak_mib, rows=count, digest=signature)

def probes(engines):
    cases = {
        "leading_zeros_and_na": "id,nome\n00042,NA\n00043,\n",
        "duplicate_header": "id,id\n1,2\n",
        "missing_field": "id,nome\n1\n",
        "unclosed_quote": 'id,nome\n1,"abc\n',
        "mixed_numeric": "id,valor\n1,23\n2,erro\n",
    }
    output = {}
    for name, s in cases.items():
        result = {}
        for engine in engines:
            try:
                if engine == "pandas":
                    import pandas as pd
                    d = pd.read_csv(io.StringIO(s))
                    result[engine] = {"columns": list(d.columns), "types": [str(t) for t in d.dtypes],
                                      "rows": json.loads(d.to_json(orient="values"))}
                elif engine == "arrow":
                    import pyarrow as pa
                    import pyarrow.csv as ac
                    d = ac.read_csv(pa.BufferReader(s.encode("utf-8")))
                    result[engine] = {"columns": d.column_names, "types": [str(t) for t in d.schema.types],
                                      "rows": [x.to_pylist() for x in d.columns]}
                else:
                    result[engine] = list(csv.reader(io.StringIO(s), strict=True))
            except Exception as e:
                result[engine] = {"error": type(e).__name__}
        output[name] = result
    return output

def main():
    p = argparse.ArgumentParser()
    p.add_argument("--worker", nargs=3)
    p.add_argument("--sizes", nargs="+", type=int, default=[100, 10000, 100000])
    p.add_argument("--reps", type=int, default=3)
    a = p.parse_args()
    if a.worker:
        print(json.dumps(worker(*a.worker), ensure_ascii=False))
        return
    if a.reps < 1 or any(n < 1 for n in a.sizes):
        p.error("positive sizes and reps required")
    engines = ["stdlib"] + [e for e, mod in [("pandas", "pandas"), ("arrow", "pyarrow")]
                            if importlib.util.find_spec(mod)]
    report = {"environment": {"os": platform.platform(), "machine": platform.machine(),
                               "python": platform.python_version(), "logical_cpus": os.cpu_count()},
              "repetitions": a.reps, "engines": engines, "benchmark": []}
    with tempfile.TemporaryDirectory() as d:
        for n in a.sizes:
            source = Path(d) / "in.csv"
            target = Path(d) / "out.csv"
            with source.open("w", newline="", encoding="utf-8") as f:
                w = csv.writer(f, lineterminator="\n")
                w.writerow(HEADER)
                w.writerows(rows(n))
            expected = digest(r for r in rows(n) if r[2] == "true")
            entry = {"input_rows": n, "input_bytes": source.stat().st_size,
                     "expected_rows": expected[0], "expected_digest": expected[1], "results": {}}
            for engine in engines:
                samples = []
                for _ in range(a.reps):
                    env = dict(os.environ, OMP_NUM_THREADS="1", OPENBLAS_NUM_THREADS="1",
                               MKL_NUM_THREADS="1", NUMEXPR_NUM_THREADS="1")
                    r = subprocess.run([sys.executable, __file__, "--worker", engine,
                                        str(source), str(target)], env=env, check=True,
                                       capture_output=True, text=True)
                    data = json.loads(r.stdout)
                    if (data["rows"], data["digest"]) != expected:
                        raise RuntimeError(f"semantic output mismatch: {engine}, {n}")
                    samples.append(data)
                keys = ("import_ms", "read_ms", "filter_ms", "write_ms", "pipeline_ms", "peak_mib")
                entry["results"][engine] = {"version": samples[0]["version"],
                    "median": {k: round(statistics.median(s[k] for s in samples), 3)
                               if samples[0][k] is not None else None for k in keys},
                    "samples": samples}
            report["benchmark"].append(entry)
    report["default_probes"] = probes(engines)
    print(json.dumps(report, ensure_ascii=False, indent=2))

if __name__ == "__main__":
    main()
