"""Generate only tiny synthetic workbooks for the isolated guard tests.

Optional regeneration needs openpyxl (3.1.5 used for the saved corpus).
Cargo tests need neither Python nor openpyxl.
"""
from __future__ import annotations

import datetime as dt
import io
import re
import struct
import warnings
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZIP_STORED, ZipFile, ZipInfo

import openpyxl

ROOT = Path(__file__).parent / "fixtures"
MAX_FILE = 64 * 1024


def save(name, data):
    assert len(data) < MAX_FILE
    (ROOT / f"{name}.xlsx").write_bytes(data)


def parts(data):
    with ZipFile(io.BytesIO(data)) as z:
        assert sum(i.file_size for i in z.infolist()) < MAX_FILE
        return [(i.filename, z.read(i)) for i in z.infolist()]


def pack(entries, compression=ZIP_DEFLATED):
    stream = io.BytesIO()
    with warnings.catch_warnings():
        warnings.simplefilter("ignore", UserWarning)
        with ZipFile(stream, "w", compression) as z:
            for name, data in entries:
                info = ZipInfo(name, (2026, 12, 27, 0, 0, 0))
                info.compress_type = compression
                info.external_attr = 0o100600 << 16
                z.writestr(info, data)
    return stream.getvalue()


def replace(entries, part, before, after):
    found = False
    out = []
    for name, data in entries:
        if name == part:
            assert before in data
            data = data.replace(before, after, 1)
            found = True
        out.append((name, data))
    assert found
    return out


def mutate_header(data, name, edit):
    # Mutate only a known tiny ZIP fixture. The declared sizes remain small.
    with ZipFile(io.BytesIO(data)) as z:
        local = z.getinfo(name).header_offset
    end = len(data) - 22
    central = struct.unpack_from("<I", data, end + 16)[0]
    while central < end:
        size, extra, comment = struct.unpack_from("<HHH", data, central + 28)
        if data[central + 46:central + 46 + size] == name.encode():
            raw = bytearray(data)
            edit(raw, local, central)
            return bytes(raw)
        central += 46 + size + extra + comment
    raise AssertionError(name)


def main():
    ROOT.mkdir(parents=True, exist_ok=True)
    wb = openpyxl.Workbook()
    fixed = dt.datetime(2026, 12, 27, tzinfo=dt.timezone.utc)
    wb.properties.created = fixed
    wb.properties.modified = fixed
    ws = wb.active
    ws.title = "Clientes"
    ws.append(["id", "nome", "idade", "ativo"])
    ws.append(["0001", "João & Ana", 22, True])
    other = wb.create_sheet("Outra")
    other.append(["id"])
    other.append(["0002"])
    stream = io.BytesIO()
    wb.save(stream)
    wb.close()
    base_parts = parts(stream.getvalue())
    base_parts = [
        (name, re.sub(rb'(</?dcterms:modified[^>]*>)[^<]*(</dcterms:modified>)',
                      rb'\g<1>2026-12-27T00:00:00Z\g<2>', data)
         if name == "docProps/core.xml" else data)
        for name, data in base_parts
    ]
    # Normalize timestamps for deterministic fixtures, while retaining real XML.
    base = pack(base_parts)
    save("openpyxl", base)
    save("stored", pack(base_parts, ZIP_STORED))

    sheet = "xl/worksheets/sheet1.xml"
    second = "xl/worksheets/sheet2.xml"
    rels = "xl/_rels/workbook.xml.rels"
    types = "[Content_Types].xml"
    book = "xl/workbook.xml"
    save("formula_other_sheet", pack(replace(base_parts, second, b"<is><t>0002</t></is>", b"<f>1+1</f><v>2</v>")))
    save("unknown_part", pack(base_parts + [("xl/extra.xml", b"<extra/>")]))
    save("macro_part", pack(base_parts + [("xl/vbaProject.bin", b"synthetic")]))
    save("duplicate_part", pack(base_parts + [(sheet, b"<dummy/>")]))
    save("traversal_part", pack(base_parts + [("../escape.xml", b"<dummy/>")]))
    save("missing_workbook", pack([(k, v) for k, v in base_parts if k != book]))
    save("external_link", pack(replace(base_parts, rels, b'Target="/xl/worksheets/sheet1.xml"', b'Target="https://example.invalid/sheet.xml" TargetMode="External"')))
    save("missing_target", pack(replace(base_parts, rels, b'Target="/xl/worksheets/sheet1.xml"', b'Target="/xl/worksheets/sheet99.xml"')))
    save("duplicate_link", pack(replace(base_parts, rels, b'Id="rId2"', b'Id="rId1"')))
    save("wrong_relationship_type", pack(replace(base_parts, rels, b'/relationships/worksheet"', b'/relationships/hyperlink"')))
    save("unbound_sheet", pack(replace(base_parts, book, b'r:id="rId2"', b'r:id="rId9"')))
    save("wrong_manifest", pack(replace(base_parts, types, b'.sheet.main+xml', b'.sheet.macroEnabled.main+xml')))
    save("missing_override", pack(replace(base_parts, types, b'PartName="/xl/workbook.xml"', b'PartName="/xl/notpresent.xml"')))
    save("doctype", pack(replace(base_parts, sheet, b"<worksheet", b"<!DOCTYPE worksheet [<!ENTITY x 'small'>]><worksheet")))
    save("unknown_reference", pack(replace(base_parts, sheet, b"Jo&#227;o &amp; Ana", b"&unknown;")))
    save("invalid_utf8", pack(replace(base_parts, sheet, b"Jo&#227;o", b"\xff")))
    save("unclosed_xml", pack(replace(base_parts, sheet, b"</worksheet>", b"")))
    save("two_roots", pack(replace(base_parts, sheet, b"</worksheet>", b"</worksheet><other/>")))
    save("duplicate_attr", pack(replace(base_parts, sheet, b"<dimension ref=", b'<dimension ref="A1" ref=')))
    save("deep_xml", pack(replace(base_parts, sheet, b"</worksheet>", b"<x>" * 65 + b"</x>" * 65 + b"</worksheet>")))
    save("non_utf8_decl", pack(replace(base_parts, sheet, b"<worksheet", b'<?xml version="1.0" encoding="UTF-16"?><worksheet')))
    save("unexpected_pi", pack(replace(base_parts, sheet, b"<worksheet", b"<?other action?><worksheet")))
    save("trailing", base + b"X")
    save("encrypted_flag", mutate_header(base, sheet, lambda b, l, c: (struct.pack_into("<H", b, l+6, 1), struct.pack_into("<H", b, c+8, 1))))
    save("crc_wrong", mutate_header(base, sheet, lambda b, l, c: (struct.pack_into("<I", b, l+14, 0), struct.pack_into("<I", b, c+16, 0))))
    save("size_understated", mutate_header(base, sheet, lambda b, l, c: (struct.pack_into("<I", b, l+22, 1), struct.pack_into("<I", b, c+24, 1))))
    save("local_mismatch", mutate_header(base, sheet, lambda b, l, c: struct.pack_into("<I", b, l+22, 1)))
    save("symlink_mode", mutate_header(base, sheet, lambda b, l, c: struct.pack_into("<I", b, c+38, 0o120777 << 16)))
    save("duplicate_eof", base + base[-22:])
    print(f"{len(list(ROOT.glob('*.xlsx')))} synthetic fixtures generated")


if __name__ == "__main__":
    main()
