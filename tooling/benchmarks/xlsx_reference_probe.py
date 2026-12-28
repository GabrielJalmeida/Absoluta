"""Reference observations on tiny synthetic XLSX workbooks, not Absoluta tests.

No user files, no network, no external links or formula execution. Workbooks
are created in memory. Only the chosen JSON report path is written.
"""
from __future__ import annotations

import argparse
import datetime as dt
import io
import json
import math
import platform
import sys
from importlib.metadata import version, PackageNotFoundError
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile

import openpyxl
import pandas as pd

SHEET = "Clientes"
MAX_FIXTURE = 64 * 1024


def package_version(name: str) -> str | None:
    try:
        return version(name)
    except PackageNotFoundError:
        return None


def make_sheet(headers, rows, edit=None, second=False) -> bytes:
    wb = openpyxl.Workbook()
    ws = wb.active
    ws.title = SHEET
    ws.append(headers)
    for row in rows:
        ws.append(row)
    if edit is not None:
        edit(ws)
    if second:
        other = wb.create_sheet("Outra")
        other.append(headers)
        other.append(["OTHER"] * len(headers))
    stream = io.BytesIO()
    wb.save(stream)
    wb.close()
    raw = stream.getvalue()
    if len(raw) > MAX_FIXTURE:
        raise ValueError("fixture too large")
    return raw


def replace_xml(raw: bytes, before: bytes, after: bytes) -> bytes:
    # Only used to change known XML from our own tiny synthetic workbook.
    stream = io.BytesIO()
    with ZipFile(io.BytesIO(raw)) as inp, ZipFile(stream, "w", ZIP_DEFLATED) as out:
        actual = 0
        for info in inp.infolist():
            actual += info.file_size
            if actual > MAX_FIXTURE:
                raise ValueError("fixture expansion too large")
            data = inp.read(info)
            if info.filename == "xl/worksheets/sheet1.xml":
                if data.count(before) != 1:
                    raise AssertionError("fixture marker missing or repeated")
                data = data.replace(before, after, 1)
            out.writestr(info.filename, data)
    result = stream.getvalue()
    if len(result) > MAX_FIXTURE:
        raise ValueError("fixture too large")
    return result


def describe(value) -> dict:
    if value is None or value is pd.NA or value is pd.NaT:
        return {"kind": "missing"}
    if not isinstance(value, (str, bool, int, float, dt.date, dt.timedelta)) and hasattr(value, "item"):
        value = value.item()
    if isinstance(value, float) and not math.isfinite(value):
        return {"kind": "nonfinite", "value": str(value)}
    if isinstance(value, (dt.date, dt.datetime, dt.time)):
        return {"kind": type(value).__name__, "value": value.isoformat()}
    if isinstance(value, dt.timedelta):
        return {"kind": "timedelta", "value": str(value)}
    if isinstance(value, (str, bool, int, float)):
        return {"kind": type(value).__name__, "value": value}
    return {"kind": type(value).__name__}


def openpyxl_view(raw: bytes, sheet: str, data_only: bool) -> dict:
    wb = openpyxl.load_workbook(io.BytesIO(raw), read_only=True,
                                data_only=data_only, keep_links=False)
    try:
        ws = wb[sheet]
        # At most the modest coordinates used by this corpus, never an
        # arbitrary workbook's declared dimensions.
        if (ws.max_row or 0) > 32 or (ws.max_column or 0) > 8:
            raise ValueError("unexpected fixture dimensions")
        rows = [[{"cell_type": getattr(c, "data_type", None),
                  **describe(c.value)}
                 for c in row] for row in ws.iter_rows()]
        return {"status": "read", "rows": rows}
    finally:
        wb.close()


def pandas_view(raw: bytes, sheet: str, strict_options: bool) -> dict:
    kwargs = {"dtype": object, "keep_default_na": False} if strict_options else {}
    frame = pd.read_excel(io.BytesIO(raw), sheet_name=sheet, engine="openpyxl",
                          **kwargs)
    return {"status": "read",
            "columns": [describe(c) for c in frame.columns],
            "rows": [[describe(v) for v in row]
                     for row in frame.itertuples(index=False, name=None)]}


def observe(fn, *args) -> dict:
    try:
        return fn(*args)
    except Exception as exc:
        # Do not retain raw exception messages; observations only.
        return {"status": "error", "type": type(exc).__name__}


def fixtures():
    yield "typed_text_id", make_sheet(
        ["id", "nome", "idade", "ativo"], [["0001", "João", 22, True],
        ["0002", "Ana", 26, False]], second=True), SHEET, "accept"
    yield "numeric_id_formatted", make_sheet(
        ["id", "ativo"], [[1, True]], lambda ws: setattr(ws["A2"], "number_format", "0000")
    ), SHEET, "reject_text_id"
    yield "literal_na", make_sheet(["id", "nome"], [["0001", "NA"], ["0002", "NULL"]]), SHEET, "accept_literal_text"
    raw = make_sheet(["id", "n"], [["0001", "=1+1"]])
    yield "formula_uncached", raw, SHEET, "reject_formula"
    cached = replace_xml(raw, b"<f>1+1</f><v></v>", b"<f>1+1</f><v>2</v>")
    yield "formula_cached", cached, SHEET, "reject_formula"
    yield "blank_cell", make_sheet(["id", "nome"], [["0001", None], ["0002", "Ana"]]), SHEET, "reject_missing"
    yield "empty_text_cell", make_sheet(["id", "nome"], [["0001", ""], ["0002", "Ana"]]), SHEET, "requires_explicit_empty_policy"
    yield "duplicate_header", make_sheet(["id", "id"], [["0001", "0002"]]), SHEET, "reject_header"
    yield "date_style", make_sheet(["id", "idade"], [["0001", dt.date(2026, 12, 27)]]), SHEET, "reject_date"
    yield "missing_sheet", make_sheet(["id", "ativo"], [["0001", True]], second=True), "Ausente", "reject_sheet"
    yield "header_only", make_sheet(["id", "ativo"], []), SHEET, "accept_empty_table"
    dims = make_sheet(["id", "ativo"], [["0001", True]])
    dims = replace_xml(dims, b'<dimension ref="A1:B2"/>', b'<dimension ref="A1:A1"/>')
    yield "wrong_dimension", dims, SHEET, "reject_inconsistent_dimension"


def run() -> dict:
    cases = []
    for name, raw, sheet, expected in fixtures():
        cases.append({
            "case": name, "compressed_bytes": len(raw),
            "absoluta_proposed_contract": expected,
            "openpyxl_formula_view": observe(openpyxl_view, raw, sheet, False),
            "openpyxl_cached_view": observe(openpyxl_view, raw, sheet, True),
            "pandas_defaults": observe(pandas_view, raw, sheet, False),
            "pandas_object_no_default_na": observe(pandas_view, raw, sheet, True),
        })
    return {
        "scope": "observations on generated fixtures only; not an Absoluta implementation or benchmark",
        "python": platform.python_version(), "platform": platform.platform(),
        "openpyxl": package_version("openpyxl"), "pandas": package_version("pandas"),
        "python_calamine": package_version("python-calamine"),
        "pandas_engine": "openpyxl", "fixture_count": len(cases),
        "cases": cases,
    }


def verify(report: dict) -> None:
    cases = {case["case"]: case for case in report["cases"]}
    if len(cases) != 12:
        raise AssertionError("incomplete corpus")
    # A healthy positive reference and absent sheet are required to make
    # any observations useful. All other outcomes are recorded verbatim,
    # not rated as vulnerabilities or as conformance failures.
    for mode in ("openpyxl_formula_view", "openpyxl_cached_view",
                 "pandas_defaults", "pandas_object_no_default_na"):
        if cases["typed_text_id"][mode]["status"] != "read":
            raise AssertionError(f"positive fixture did not open: {mode}")
        if cases["missing_sheet"][mode]["status"] != "error":
            raise AssertionError(f"missing sheet unexpectedly opened: {mode}")
    if cases["formula_cached"]["openpyxl_formula_view"]["rows"][1][1].get("cell_type") != "f":
        raise AssertionError("cached fixture did not preserve the formula")
    if cases["formula_cached"]["openpyxl_cached_view"]["rows"][1][1].get("value") != 2:
        raise AssertionError("cached fixture does not contain expected cache")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    report = run()
    verify(report)
    # Refuse an existing path; never overwrite a previous result.
    with args.output.open("x", encoding="utf-8", newline="\n") as file:
        json.dump(report, file, ensure_ascii=False, allow_nan=False, indent=2)
        file.write("\n")
    print(f"Observed {report['fixture_count']} fixtures across 4 reader configurations.")
    print(f"openpyxl {report['openpyxl']}; pandas {report['pandas']}; engine=openpyxl")
    print("Positive and cached formula controls verified; no Absoluta XLSX tests claimed.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
