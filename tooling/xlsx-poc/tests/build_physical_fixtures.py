"""Small deterministic synthetic fixtures; no user data or external access.

Optional regeneration: xlsxwriter 3.3.5. The included XLSX bytes suffice for Cargo.
"""
from __future__ import annotations

import datetime as dt
import io
import struct
import zipfile
import zlib
from pathlib import Path

import xlsxwriter

ROOT = Path(__file__).parent / "fixtures" / "physical"


def workbook(n):
    stream = io.BytesIO()
    with xlsxwriter.Workbook(stream, {"in_memory": True}) as book:
        book.set_properties({"created": dt.datetime(2026, 12, 27)})
        sheet = book.add_worksheet("Clientes")
        sheet.write_row(0, 0, ["id", "nome", "idade", "ativo"])
        for i in range(1, n + 1):
            sheet.write_row(i, 0, [f"{i:05d}", "João & Ana", 20 + i % 70, i % 2 == 1])
        other = book.add_worksheet("Outra")
        other.write_row(0, 0, ["id"])
        other.write_row(1, 0, ["00002"])
    return stream.getvalue()


def formula_literal():
    stream = io.BytesIO()
    with xlsxwriter.Workbook(stream, {"in_memory": True}) as book:
        book.set_properties({"created": dt.datetime(2026, 12, 27)})
        sheet = book.add_worksheet("Clientes")
        sheet.write_string(0, 0, "v")
        sheet.write_string(1, 0, "normal")
        sheet.write_string(2, 0, "=1+2")
    return stream.getvalue()


def verify(data):
    assert len(data) <= 1024 * 1024
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        assert z.testzip() is None
        assert len(z.infolist()) <= 128
        assert max(x.file_size for x in z.infolist()) <= 2 * 1024 * 1024
        assert sum(x.file_size for x in z.infolist()) <= 8 * 1024 * 1024
        for info in z.infolist():
            assert info.flag_bits & ~0x0806 == 0
            assert not info.extra and not info.comment
    return data


def replace_stream(data, part, transform):
    """Alter the compressed slice only; maintain all framing and offsets."""
    eocd = len(data) - 22
    central = struct.unpack_from("<I", data, eocd + 16)[0]
    records = []
    at = central
    while at < eocd:
        assert data[at:at + 4] == b"PK\x01\x02"
        name_len, extra_len, comment_len = struct.unpack_from("<HHH", data, at + 28)
        end = at + 46 + name_len + extra_len + comment_len
        record = bytearray(data[at:end])
        name = record[46:46 + name_len].decode("ascii")
        offset = struct.unpack_from("<I", record, 42)[0]
        records.append((name, offset, record))
        at = end

    _, local, chosen = next(x for x in records if x[0] == part)
    size = struct.unpack_from("<I", chosen, 20)[0]
    name_len, extra_len = struct.unpack_from("<HH", data, local + 26)
    start = local + 30 + name_len + extra_len
    old = data[start:start + size]
    replacement = transform(old)
    delta = len(replacement) - size
    prefix = bytearray(data[:start] + replacement + data[start + size:central])
    struct.pack_into("<I", prefix, local + 18, len(replacement))
    for name, offset, record in records:
        if name == part:
            struct.pack_into("<I", record, 20, len(replacement))
        if offset > local:
            struct.pack_into("<I", record, 42, offset + delta)
    tail = bytearray(data[eocd:])
    struct.pack_into("<I", tail, 16, central + delta)
    return bytes(prefix) + b"".join(r for _, _, r in records) + bytes(tail)


def raw_deflate(data):
    comp = zlib.compressobj(wbits=-15)
    return comp.compress(data) + comp.flush()


def main():
    ROOT.mkdir(parents=True, exist_ok=True)
    for n in (1, 100, 1000, 10000):
        data = verify(workbook(n))
        (ROOT / f"writer_{n}.xlsx").write_bytes(data)
    (ROOT / "formula_literal.xlsx").write_bytes(verify(formula_literal()))
    data = (ROOT / "writer_1.xlsx").read_bytes()
    target = "xl/worksheets/sheet1.xml"
    for name, edit in {
        "suffix": lambda stream: stream + b"\x00",
        "concatenated": lambda stream: stream + raw_deflate(b"extra"),
        "truncated": lambda stream: stream[:-1],
    }.items():
        changed = replace_stream(data, target, edit)
        assert len(changed) < 64 * 1024
        (ROOT / f"{name}.xlsx").write_bytes(changed)


if __name__ == "__main__":
    main()
