"""Deterministic, synthetic typed XLSX corpus; no real files or internet.

Run after the preceding fixture patch. Optional --base for working copies.
Uses zipfile for package construction; Rust tests embed the output bytes.
"""
from __future__ import annotations

import argparse
import io
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo
from xml.sax.saxutils import escape

ROOT = Path(__file__).parent / "fixtures" / "typed"
NS = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"
REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
TYPES = "[Content_Types].xml"
BOOK = "xl/_rels/workbook.xml.rels"
SHEET = "xl/worksheets/sheet1.xml"

def pack(parts):
    stream = io.BytesIO()
    with ZipFile(stream, "w") as z:
        for name, data in parts.items():
            info = ZipInfo(name, (2026, 12, 27, 0, 0, 0))
            info.compress_type = ZIP_DEFLATED
            info.external_attr = 0o100600 << 16
            z.writestr(info, data)
    raw = stream.getvalue()
    assert len(raw) < 128 * 1024
    assert sum(map(len, parts.values())) < 512 * 1024
    return raw

def text(ref, value):
    return f'<c r="{ref}" t="inlineStr"><is><t xml:space="preserve">{escape(value)}</t></is></c>'

def raw_text(ref, xml_text):
    return f'<c r="{ref}" t="inlineStr"><is><t>{xml_text}</t></is></c>'

def num(ref, value, style=None):
    s = "" if style is None else f' s="{style}"'
    return f'<c r="{ref}" t="n"{s}><v>{value}</v></c>'

def shared(ref, index):
    return f'<c r="{ref}" t="s"><v>{index}</v></c>'

def boolean(ref, value):
    return f'<c r="{ref}" t="b"><v>{value}</v></c>'

def row(n, *cells, extra=""):
    return f'<row r="{n}"{extra}>{"".join(cells)}</row>'

def worksheet(rows, dim, extras=""):
    return (f'<worksheet xmlns="{NS}"><dimension ref="{dim}"/>'
            f'<sheetData>{"".join(rows)}</sheetData>{extras}</worksheet>').encode()

def sst(items, count, unique=None):
    unique = len(items) if unique is None else unique
    strings = "".join(f'<si><t xml:space="preserve">{escape(s)}</t></si>' for s in items)
    return f'<sst xmlns="{NS}" count="{count}" uniqueCount="{unique}">{strings}</sst>'.encode()

def styles(base, fmt=0, parent_fmt=0):
    # Real openpyxl style part; change only cell/base numeric attributes.
    data = base["xl/styles.xml"]
    assert b'<cellXfs count="1"><xf numFmtId="0"' in data
    assert b'<cellStyleXfs count="1"><xf numFmtId="0"' in data
    return data.replace(b'<cellXfs count="1"><xf numFmtId="0"',
                        f'<cellXfs count="1"><xf numFmtId="{fmt}"'.encode(), 1).replace(
                         b'<cellStyleXfs count="1"><xf numFmtId="0"',
                         f'<cellStyleXfs count="1"><xf numFmtId="{parent_fmt}"'.encode(), 1)

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--base", type=Path, default=ROOT.parent / "openpyxl.xlsx")
    args = parser.parse_args()
    ROOT.mkdir(parents=True, exist_ok=True)
    with ZipFile(args.base) as z:
        base = {name: z.read(name) for name in z.namelist()}

    def save(name, rows, dim, *, strings=None, style=None, extras="", mutate=None):
        p = dict(base)
        p[SHEET] = worksheet(rows, dim, extras)
        if strings is not None:
            p["xl/sharedStrings.xml"] = strings
            p[TYPES] = p[TYPES].replace(b"</Types>",
                b'<Override PartName="/xl/sharedStrings.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml"/></Types>')
            p[BOOK] = p[BOOK].replace(b"</Relationships>",
                f'<Relationship Type="{REL}/sharedStrings" Target="sharedStrings.xml" Id="rId99"/></Relationships>'.encode())
        if style is not None:
            p["xl/styles.xml"] = style
        if mutate:
            mutate(p)
        (ROOT / (name + ".xlsx")).write_bytes(pack(p))

    hdr = row(1, text("A1","id"),text("B1","nome"),text("C1","idade"),text("D1","ativo"))
    good = row(2, text("A2","0001"),text("B2","NA"),num("C2","22"),boolean("D2",1))
    single = row(1,text("A1","v"))
    save("header_only",[hdr],"A1:D1")
    save("literal_text",[hdr,good,row(3,text("A3","0002"),text("B3","NULL"),num("C3","26"),boolean("D3",0))],"A1:D3")
    save("explicit_empty",[hdr,row(2,text("A2","0001"),text("B2",""),num("C2","-2.5e1"),boolean("D2",1))],"A1:D2")
    items = ["id","nome","idade","ativo","0001","NA","0002",""]
    sh = row(1,*[shared(f"{c}1",i) for i,c in enumerate("ABCD")])
    sr = row(2,shared("A2",4),shared("B2",5),num("C2","22"),boolean("D2",1))
    sr2 = row(3,shared("A3",6),shared("B3",7),num("C3","26"),boolean("D3",0))
    save("shared",[sh,sr,sr2],"A1:D3",strings=sst(items,8))
    save("shared_bad_index",[sh,row(2,shared("A2",99),shared("B2",5),num("C2","22"),boolean("D2",1))],"A1:D2",strings=sst(items,6))
    save("shared_wrong_count",[sh,sr,sr2],"A1:D3",strings=sst(items,7))
    save("shared_wrong_unique",[sh,sr,sr2],"A1:D3",strings=sst(items,8,99))
    save("shared_missing",[single,row(2,shared("A2",0))],"A1:A2")
    save("header_wrong",[row(1,text("A1","nome"),text("B1","id"),text("C1","idade"),text("D1","ativo")),good],"A1:D2")
    save("id_number",[hdr,row(2,num("A2","1"),text("B2","NA"),num("C2","22"),boolean("D2",1))],"A1:D2")
    save("bool_text",[hdr,row(2,text("A2","0001"),text("B2","NA"),num("C2","22"),text("D2","true"))],"A1:D2")
    save("bool_invalid",[hdr,row(2,text("A2","0001"),text("B2","NA"),num("C2","22"),boolean("D2",2))],"A1:D2")
    save("missing_cell",[hdr,row(2,text("A2","0001"),'<c r="B2" t="inlineStr"/>',num("C2","22"),boolean("D2",1))],"A1:D2")
    save("short_row",[hdr,row(2,text("A2","0001"),text("B2","NA"),num("C2","22"))],"A1:D2")
    save("long_row",[single,row(2,text("A2","x"),text("B2","y"))],"A1:B2")
    save("row_gap",[single,row(3,text("A3","x"))],"A1:A3")
    save("duplicate_cell",[single,row(2,text("A2","x"),text("A2","y"))],"A1:A2")
    save("wrong_row",[single,row(2,text("A3","x"))],"A1:A2")
    save("dimension_mismatch",[hdr,good],"A1:A1")
    save("column_limit",[row(1,text("DY1","v"))],"A1:DY1")
    save("row_limit",[single],"A1:A10002")
    save("invalid_style",[single,row(2,num("A2","12",9))],"A1:A2")
    save("date_style",[single,row(2,num("A2","45900"))],"A1:A2",style=styles(base,14))
    save("money_style",[single,row(2,num("A2","12.5"))],"A1:A2",style=styles(base,7))
    save("inherited_style",[single,row(2,num("A2","1"))],"A1:A2",style=styles(base,0,14))
    save("date_cell",[single,row(2,'<c r="A2" t="d"><v>2026-12-27</v></c>')],"A1:A2")
    save("rich_text",[single,row(2,'<c r="A2" t="inlineStr"><is><r><t>abc</t></r></is></c>')],"A1:A2")
    save("escaped_text",[single,row(2,text("A2","_x000D_"))],"A1:A2")
    save("control_text",[single,row(2,raw_text("A2","a&#x202E;b"))],"A1:A2")
    save("rebinding",[single,row(2,'<c xmlns="urn:other" r="A2" t="inlineStr"><is><t>abc</t></is></c>')],"A1:A2")
    save("merged",[single,row(2,text("A2","x"))],"A1:A2",extras='<mergeCells count="1"><mergeCell ref="A1:A2"/></mergeCells>')
    save("row_style",[single,row(2,num("A2","1"),extra=' s="1" customFormat="1"')],"A1:A2")
    save("numbers",[row(1,text("A1","i"),text("B1","f")),row(2,num("A2","999999999999999"),num("B2","-0.0")),row(3,num("A3","-2.50e1"),num("B3","1.25e2"))],"A1:B3")
    save("too_precise_int",[single,row(2,num("A2","1000000000000000"))],"A1:A2")
    save("fraction_to_int",[single,row(2,num("A2","1.0000000000000001"))],"A1:A2")
    save("underflow",[single,row(2,num("A2","1e-999"))],"A1:A2")
    save("overflow",[single,row(2,num("A2","1e309"))],"A1:A2")
    save("field_exact",[single,row(2,text("A2","é"*32768))],"A1:A2")
    save("field_over",[single,row(2,text("A2","é"*32768+"x"))],"A1:A2")
    save("text_budget_exact",[single]+[row(i,shared(f"A{i}",0)) for i in range(2,18)],"A1:A17",strings=sst(["a"*65536],16))
    save("text_budget_over",[single]+[row(i,shared(f"A{i}",0)) for i in range(2,19)],"A1:A18",strings=sst(["a"*65536],17))
    save("line_normalization",[single,row(2,raw_text("A2","a\r\nb&#13;c"))],"A1:A2")
    def other_bad(p):
        p["xl/worksheets/sheet2.xml"] = worksheet([row(1,text("A1","id")),row(3,text("A3","0002"))],"A1:A3")
    save("bad_other_sheet",[hdr,good],"A1:D2",mutate=other_bad)
    def swapped_sheet_paths(p):
        p[BOOK] = p[BOOK].replace(b'Target="/xl/worksheets/sheet1.xml"',b'Target="/xl/worksheets/sheetX.xml"').replace(
            b'Target="/xl/worksheets/sheet2.xml"',b'Target="/xl/worksheets/sheet1.xml"').replace(
            b'Target="/xl/worksheets/sheetX.xml"',b'Target="/xl/worksheets/sheet2.xml"')
    save("swapped_relations",[hdr,good],"A1:D2",mutate=swapped_sheet_paths)
    def duplicate_sheet_id(p):
        p["xl/workbook.xml"] = p["xl/workbook.xml"].replace(b'sheetId="2"',b'sheetId="1"')
    save("duplicate_sheet_id",[hdr,good],"A1:D2",mutate=duplicate_sheet_id)
    print(f"{len(list(ROOT.glob('*.xlsx')))} typed fixtures generated")

if __name__ == "__main__":
    main()
