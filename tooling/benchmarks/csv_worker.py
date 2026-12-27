"""Typed eager CSV reference workers. No Absoluta production dependencies.

Each child uses only its selected engine. Native reader/writer behavior is
intentional: no universal grants, formula protection or no-clobber wrapper.
Run via csv_benchmark.py, which supplies synthetic fixtures only.
"""
import csv
import inspect
import re
import sys
from pathlib import Path

HEADER = ["id", "nome", "ativo", "centavos"]
INTEGER = re.compile(r"[+-]?[0-9]+\Z")


def typed_record(record):
    ident, name, active, cents = record
    if active not in ("true", "false"):
        raise ValueError("expected true or false")
    if not INTEGER.fullmatch(cents):
        raise ValueError("expected decimal integer")
    value = int(cents)
    if not -(2**63) <= value < 2**63:
        raise ValueError("int64 out of range")
    return [ident, name, active == "true", value]


def typed_csv(path):
    with Path(path).open(encoding="utf-8-sig", newline="") as stream:
        reader = csv.reader(stream, strict=True)
        if next(reader, None) != HEADER:
            raise ValueError("header mismatch")
        return [typed_record(record) for record in reader]


def stdlib(source, target):
    data = typed_csv(source)
    selected = [row for row in data if row[2]]
    with Path(target).open("w", encoding="utf-8", newline="") as stream:
        writer = csv.writer(stream, lineterminator="\n")
        writer.writerow(HEADER)
        writer.writerows((i, n, "true" if a else "false", c)
                         for i, n, a, c in selected)


def pandas(source, target):
    import pandas as pd

    data = pd.read_csv(source, sep=",", header=0,
                       dtype={"id": str, "nome": str, "ativo": bool,
                              "centavos": "int64"},
                       keep_default_na=False, true_values=["true"],
                       false_values=["false"], on_bad_lines="error",
                       encoding="utf-8")
    if list(data.columns) != HEADER:
        raise ValueError("header mismatch")
    if data.isna().to_numpy().any():
        raise ValueError("null values are outside the typed contract")
    selected = data.loc[data["ativo"]].copy()
    selected["ativo"] = selected["ativo"].map({True: "true", False: "false"})
    selected.to_csv(target, index=False, lineterminator="\n", encoding="utf-8")


def polars_read_options(parameters, thread_pool_size):
    """Select only supported CSV options across Polars 1.x and 2.x.

    The launcher sets POLARS_MAX_THREADS before the child imports Polars;
    verify the actual pool irrespective of the CSV API version.
    """
    if thread_pool_size != 1:
        raise RuntimeError("expected one Polars thread; launch through csv_benchmark")
    options = {"separator": ",", "has_header": True, "ignore_errors": False}
    required = set(options) | {"schema"}
    if not required.issubset(parameters):
        raise RuntimeError("unsupported Polars CSV signature")
    if "empty_string_is_null" in parameters:
        options["empty_string_is_null"] = False
    elif "missing_utf8_is_empty_string" in parameters:
        options["missing_utf8_is_empty_string"] = True
    else:
        raise RuntimeError("unsupported Polars empty-text option")
    # Polars 2.0 dispatches read_csv to scan_csv.collect and removed
    # n_threads. The global thread pool remains limited and verified.
    if "n_threads" in parameters:
        options["n_threads"] = 1
    if "extra_columns" in parameters:
        options["extra_columns"] = "raise"
    elif "truncate_ragged_lines" in parameters:
        options["truncate_ragged_lines"] = False
    else:
        raise RuntimeError("unsupported Polars extra-column option")
    if "missing_columns" in parameters:
        options["missing_columns"] = "raise"
    return options


def polars(source, target):
    import polars as pl

    options = polars_read_options(inspect.signature(pl.read_csv).parameters,
                                  pl.thread_pool_size())
    data = pl.read_csv(source,
                       schema={"id": pl.String, "nome": pl.String,
                               "ativo": pl.Boolean, "centavos": pl.Int64},
                       **options)
    if data.columns != HEADER:
        raise ValueError("header mismatch")
    if any(data.null_count().row(0)):
        raise ValueError("null values are outside the typed contract")
    data.filter(pl.col("ativo")).write_csv(target, line_terminator="\n")


def duckdb(source, target):
    import duckdb

    # Only fixed relative names in the fixture working directory. No
    # interpolated SQL from input content or user-supplied SQL.
    if (source, target) != ("entrada/clientes.csv", "saida/ativos.csv"):
        raise ValueError("unexpected fixture paths")
    with duckdb.connect(":memory:", config={"threads": 1,
                                          "preserve_insertion_order": True}) as db:
        db.execute('''
            CREATE TABLE dados AS SELECT * FROM read_csv(
                'entrada/clientes.csv', auto_detect=false, header=true,
                delim=',', quote='"', escape='"', parallel=false,
                strict_mode=true, ignore_errors=false,
                columns={'id':'VARCHAR','nome':'VARCHAR',
                         'ativo':'BOOLEAN','centavos':'BIGINT'},
                force_not_null=['id','nome'])
        ''')
        if db.execute("""
            SELECT count(*) FROM dados WHERE id IS NULL OR nome IS NULL
                OR ativo IS NULL OR centavos IS NULL
        """).fetchone()[0]:
            raise ValueError("null values are outside the typed contract")
        # Full eager materialization before filtering, like the other
        # implementations. This is not a benchmark of lazy SQL optimization.
        db.execute('''
            COPY (SELECT * FROM dados WHERE ativo = true)
            TO 'saida/ativos.csv' (FORMAT CSV, HEADER true, DELIMITER ',')
        ''')


def pyarrow(source, target):
    import pyarrow as pa
    import pyarrow.csv as ac

    pa.set_cpu_count(1)
    data = ac.read_csv(source,
                       read_options=ac.ReadOptions(use_threads=False),
                       parse_options=ac.ParseOptions(
                           delimiter=",", newlines_in_values=True),
                       convert_options=ac.ConvertOptions(
                           column_types={"id": pa.string(), "nome": pa.string(),
                                         "ativo": pa.bool_(), "centavos": pa.int64()},
                           null_values=[], true_values=["true"], false_values=["false"],
                           strings_can_be_null=False))
    if data.column_names != HEADER:
        raise ValueError("header mismatch")
    if any(column.null_count for column in data.columns):
        raise ValueError("null values are outside the typed contract")
    ac.write_csv(data.filter(data["ativo"]), target)


ENGINES = {"stdlib": stdlib, "pandas": pandas, "polars": polars,
           "duckdb": duckdb, "pyarrow": pyarrow}


if __name__ == "__main__":
    if len(sys.argv) != 2 or sys.argv[1] not in ENGINES:
        raise SystemExit("usage: csv_worker.py ENGINE")
    ENGINES[sys.argv[1]]("entrada/clientes.csv", "saida/ativos.csv")
