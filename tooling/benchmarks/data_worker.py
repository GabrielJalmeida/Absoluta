"""Reference adapters for synthetic, trusted F4d.5 workloads.

Not secure XLSX decoders, nor substitutes for the Absoluta effect model.
"""
import csv
import json
import math
import sys
from pathlib import Path

HEADER = ("id", "nome", "idade", "ativo")


def unique_object(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError("duplicate field")
        result[key] = value
    return result


def checked_row(row, *, excel=False):
    ident, name, age, active = row
    # Excel numbers may be exposed as binary64 by an engine. Explicit,
    # lossless conversion for integral, bounded ages in this workload.
    if excel and type(age) is float and math.isfinite(age) and age.is_integer():
        age = int(age)
    if (type(ident) is not str or type(name) is not str
            or type(age) is not int or not -(2**63) <= age < 2**63
            or type(active) is not bool):
        raise ValueError("unexpected cell type")
    return [ident, name, age, active]


def checked_matrix(matrix):
    rows = iter(matrix)
    if tuple(next(rows, ())) != HEADER:
        raise ValueError("unexpected header")
    return [checked_row(row, excel=True) for row in rows]


def records(engine, source):
    if engine == "stdlib-json":
        data = json.loads(source.read_bytes().decode("utf-8"), object_pairs_hook=unique_object)
        if type(data) is not list:
            raise ValueError("expected array")
        result = []
        for obj in data:
            if type(obj) is not dict or set(obj) != set(HEADER):
                raise ValueError("unexpected fields")
            result.append(checked_row([obj[k] for k in HEADER]))
        return result
    if engine == "openpyxl":
        from openpyxl import load_workbook
        book = load_workbook(source, read_only=True, data_only=False, keep_links=False)
        try:
            return checked_matrix(book["Clientes"].iter_rows(values_only=True))
        finally:
            book.close()
    if engine == "pandas-openpyxl":
        import pandas as pd
        frame = pd.read_excel(source, sheet_name="Clientes", engine="openpyxl",
                              dtype=object, keep_default_na=False, na_filter=False)
        return checked_matrix([tuple(frame.columns), *frame.itertuples(index=False, name=None)])
    if engine == "calamine":
        from python_calamine import CalamineWorkbook
        book = CalamineWorkbook.from_path(str(source))
        return checked_matrix(book.get_sheet_by_name("Clientes").to_python(skip_empty_area=False))
    raise ValueError("unknown engine")


def write_csv(path, rows):
    with path.open("x", encoding="utf-8", newline="") as file:
        writer = csv.writer(file, lineterminator="\n")
        writer.writerow(HEADER)
        writer.writerows((i, name, age, "true" if active else "false")
                         for i, name, age, active in rows if active)


def main():
    engine, format_name = sys.argv[1:]
    path = Path("entrada") / f"clientes.{format_name}"
    write_csv(Path("saida/ativos.csv"), records(engine, path))


if __name__ == "__main__":
    main()
