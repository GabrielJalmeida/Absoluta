"""Synthetic integration smoke test for the locally built experimental executable.

Uses only fresh, dedicated fixture directories. No external data, user files,
ambient script authority or automatic recovery/cleanup of a failed journal.
"""
from pathlib import Path
import os
import subprocess
import tempfile


SOURCE = "project/programa.abs"
DATA = b"Absoluta synthetic CI data\n"


def require(condition: bool, message: str) -> None:
    if not condition:
        raise RuntimeError(message)


def invoke(binary: Path, anchor: Path, *args: str, expected: int = 0) -> str:
    result = subprocess.run(
        [str(binary), *args],
        cwd=anchor,
        capture_output=True,
        encoding="utf-8",
        errors="replace",
        timeout=30,
        check=False,
    )
    require(
        result.returncode == expected,
        f"Unexpected exit code {result.returncode} for {args!r}; "
        f"expected {expected}. stdout={result.stdout!r}; stderr={result.stderr!r}",
    )
    if expected == 0:
        require(not result.stderr, f"Unexpected stderr for {args!r}: {result.stderr!r}")
        return result.stdout
    require(not result.stdout, f"Unexpected stdout for rejected operation {args!r}")
    return result.stderr


def fixture(root: Path, name: str, program: str) -> Path:
    anchor = root / name
    anchor.mkdir()
    (anchor / "project/entrada").mkdir(parents=True)
    (anchor / "project/saida").mkdir()
    (anchor / "project/entrada/dados.txt").write_bytes(DATA)
    (anchor / SOURCE).write_bytes(program.encode("utf-8"))
    return anchor


def smoke_read_write(binary: Path, root: Path) -> None:
    anchor = fixture(
        root,
        "read-write",
        'read dados from: "entrada/dados.txt"\n'
        'show dados\n'
        'save dados to: "saida/resultado.txt"\n',
    )
    invoke(binary, anchor, "files", "init", SOURCE)
    output = invoke(binary, anchor, SOURCE, "-r", "entrada", "-w", "saida")
    # show appends a newline; the actual saved file must not add one.
    require(output == DATA.decode("utf-8") + "\n", "Unexpected displayed text")
    require(
        (anchor / "project/saida/resultado.txt").read_bytes() == DATA,
        "Read/write did not preserve the original bytes",
    )
    status = invoke(binary, anchor, "files", "status", SOURCE)
    for expected in (
        "History: available",
        "Runs: 1/16",
        "Run #1: sealed-completed",
        "fs.read: confirmed",
        "fs.write.new: confirmed (metadata evidence)",
    ):
        require(expected in status, f"Missing status: {expected}")
    print("PASS: authorized read/write, exact bytes and sealed journal")


def smoke_csv(binary: Path, root: Path) -> None:
    anchor = fixture(
        root,
        "csv-read-write",
        'read clientes from: "entrada/clientes.csv" columns:\n'
        '    text id\n'
        '    text nome\n'
        '    int idade\n'
        '    bool ativo\n'
        'ativos = filter clientes where ativo == true\n'
        'save ativos to: "saida/ativos.csv"\n'
        'show len(ativos)\n',
    )
    input_path = anchor / "project/entrada/clientes.csv"
    output_path = anchor / "project/saida/ativos.csv"
    original = (
        "id,nome,idade,ativo\r\n"
        "0001,João,22,true\r\n"
        "0002,Maria,31,false\r\n"
        "0003,Ana,26,true\r\n"
    ).encode("utf-8")
    expected = (
        "id,nome,idade,ativo\n"
        "0001,João,22,true\n"
        "0003,Ana,26,true\n"
    ).encode("utf-8")
    input_path.write_bytes(original)
    invoke(binary, anchor, "files", "init", SOURCE)
    denied = invoke(binary, anchor, SOURCE, "-r", "entrada", expected=4)
    require("ABS-CAP-001" in denied, "Expected denied CSV write")
    require(not output_path.exists(), "Denied CSV created output")
    require("Runs: 0/16" in invoke(binary, anchor, "files", "status", SOURCE),
            "Denied CSV reserved a run")
    result = invoke(binary, anchor, SOURCE, "-r", "entrada", "-w", "saida")
    require(result == "2\n", "Wrong count of active CSV rows")
    require(output_path.read_bytes() == expected, "Incorrect serialized CSV bytes")
    require(input_path.read_bytes() == original, "Source CSV modified")
    status = invoke(binary, anchor, "files", "status", SOURCE)
    for label in (
        "Runs: 1/16",
        "Run #1: sealed-completed",
        "#1 fs.read: confirmed",
        "#2 fs.write.new: confirmed (metadata evidence)",
    ):
        require(label in status, f"Missing CSV journal status: {label}")
    rejected = invoke(binary, anchor, SOURCE, "-r", "entrada", "-w", "saida", expected=3)
    require("ABS-RUN-008" in rejected, "Expected CSV no-clobber conflict")
    require(output_path.read_bytes() == expected, "Existing CSV was overwritten")
    require(input_path.read_bytes() == original, "Source CSV modified after conflict")
    status = invoke(binary, anchor, "files", "status", SOURCE)
    require("Run #2: sealed-stopped" in status and
            "#2 fs.write.new: failed-known" in status,
            "CSV conflict not retained as known stopped run")
    print("PASS: real typed CSV, grant denial, exact bytes, no-clobber and journal")


def smoke_json(binary: Path, root: Path) -> None:
    csv_bytes = "id,nome,idade,ativo\n0001,João,22,true\n0002,Maria,31,false\n".encode("utf-8")
    json_bytes = '[{"id":"0001","nome":"João","idade":22,"ativo":true}]'.encode("utf-8")
    for source_format, dest_format, original, expected in (
        ("csv", "json", csv_bytes, json_bytes),
        ("json", "csv", json_bytes, "id,nome,idade,ativo\n0001,João,22,true\n".encode("utf-8")),
    ):
        anchor = fixture(
            root,
            f"{source_format}-to-{dest_format}",
            f'read clientes from: "entrada/clientes.{source_format}" columns:\n'
            '    text id\n    text nome\n    int idade\n    bool ativo\n'
            'ativos = filter clientes where ativo == true\n'
            f'save ativos to: "saida/ativos.{dest_format}"\n'
            'show len(ativos)\n',
        )
        input_path = anchor / f"project/entrada/clientes.{source_format}"
        output_path = anchor / f"project/saida/ativos.{dest_format}"
        input_path.write_bytes(original)
        invoke(binary, anchor, "files", "init", SOURCE)
        denied = invoke(binary, anchor, SOURCE, "-r", "entrada", expected=4)
        require("ABS-CAP-001" in denied, "Expected conversion grant denial")
        require(not output_path.exists(), "Denied conversion created output")
        require("Runs: 0/16" in invoke(binary, anchor, "files", "status", SOURCE),
                "Denied conversion reserved run")
        result = invoke(binary, anchor, SOURCE, "-r", "entrada", "-w", "saida")
        require(result == "1\n", "Wrong converted row count")
        require(output_path.read_bytes() == expected, "Wrong converted bytes")
        require(input_path.read_bytes() == original, "Source modified")
        status = invoke(binary, anchor, "files", "status", SOURCE)
        require("Run #1: sealed-completed" in status and
                "#1 fs.read: confirmed" in status and
                "#2 fs.write.new: confirmed (metadata evidence)" in status,
                "Missing conversion evidence")
        denied = invoke(binary, anchor, SOURCE, "-r", "entrada", "-w", "saida", expected=3)
        require("ABS-RUN-008" in denied, "Expected conversion no-clobber conflict")
        require(output_path.read_bytes() == expected and input_path.read_bytes() == original,
                "Conflict modified bytes")
        status = invoke(binary, anchor, "files", "status", SOURCE)
        require("Run #2: sealed-stopped" in status and "#2 fs.write.new: failed-known" in status,
                "Conversion conflict not retained")
    print("PASS: experimental CSV/JSON conversion, grant denial, exact bytes, no-clobber and journal")


def smoke_xlsx(binary: Path, root: Path, repository: Path) -> None:
    anchor = fixture(
        root,
        "xlsx-read-write",
        'read clientes from: "entrada/clientes.xlsx" sheet: "Clientes" columns:\n'
        '    text id\n'
        '    text nome\n'
        '    int idade\n'
        '    bool ativo\n'
        'ativos = filter clientes where ativo == true\n'
        'save ativos to: "saida/ativos.json"\n'
        'show len(ativos)\n',
    )
    original = (repository / "tooling/xlsx-poc/tests/fixtures/physical/writer_1.xlsx").read_bytes()
    input_path = anchor / "project/entrada/clientes.xlsx"
    output_path = anchor / "project/saida/ativos.json"
    expected = '[{"id":"00001","nome":"João & Ana","idade":21,"ativo":true}]'.encode("utf-8")
    input_path.write_bytes(original)
    invoke(binary, anchor, "files", "init", SOURCE)
    for flag, directory in (("-r", "entrada"), ("-w", "saida")):
        denied = invoke(binary, anchor, SOURCE, flag, directory, expected=4)
        require("ABS-CAP-001" in denied, "Expected XLSX grant denial")
        require(not output_path.exists(), "Denied XLSX created output")
        require("Runs: 0/16" in invoke(binary, anchor, "files", "status", SOURCE),
                "Denied XLSX reserved a run")
    output = invoke(binary, anchor, SOURCE, "-r", "entrada", "-w", "saida")
    require(output == "1\n", "Wrong XLSX active row count")
    require(output_path.read_bytes() == expected, "Wrong converted XLSX bytes")
    require(input_path.read_bytes() == original, "Source workbook modified")
    status = invoke(binary, anchor, "files", "status", SOURCE)
    for label in ("Run #1: sealed-completed", "#1 fs.read: confirmed",
                  "#2 fs.write.new: confirmed (metadata evidence)"):
        require(label in status, f"Missing XLSX journal status: {label}")
    conflict = invoke(binary, anchor, SOURCE, "-r", "entrada", "-w", "saida", expected=3)
    require("ABS-RUN-008" in conflict, "Expected XLSX no-clobber conflict")
    require(output_path.read_bytes() == expected and input_path.read_bytes() == original,
            "XLSX conflict modified bytes")
    status = invoke(binary, anchor, "files", "status", SOURCE)
    require("Run #2: sealed-stopped" in status and "#2 fs.write.new: failed-known" in status,
            "XLSX conflict not retained")

    # Invalid framing: physical read confirmed, decoder fails, no publish.
    bad = fixture(root, "xlsx-corrupt", (anchor / SOURCE).read_text(encoding="utf-8"))
    (bad / "project/entrada/clientes.xlsx").write_bytes(original + b"trailing")
    invoke(binary, bad, "files", "init", SOURCE)
    error = invoke(binary, bad, SOURCE, "-r", "entrada", "-w", "saida", expected=3)
    require("ABS-RUN-008" in error, "Expected invalid workbook failure")
    require(not (bad / "project/saida/ativos.json").exists(), "Invalid XLSX published")
    status = invoke(binary, bad, "files", "status", SOURCE)
    require("Run #1: sealed-stopped" in status and "#1 fs.read: confirmed" in status
            and "fs.write.new" not in status, "Invalid workbook journal mismatch")
    print("PASS: experimental XLSX conversion, grant denial, exact bytes, no-clobber and decoder rejection")



def smoke_inspect(binary: Path, root: Path, repository: Path) -> None:
    program = (repository / "examples/data/document_inspection.abs").read_text(encoding="utf-8")
    anchor = fixture(root, "document-inspect", program)
    inputs = {
        "clientes.xlsx": (repository / "tooling/xlsx-poc/tests/fixtures/physical/writer_1.xlsx").read_bytes(),
        "clientes.csv": "id,nome,idade,ativo\n00001,João & Ana,21,true\n".encode("utf-8"),
        "clientes.json": '[{"id":"00001","nome":"João & Ana","idade":21,"ativo":true}]'.encode("utf-8"),
    }
    for name, data in inputs.items():
        (anchor / "project/entrada" / name).write_bytes(data)
    invoke(binary, anchor, "files", "init", SOURCE)
    denied = invoke(binary, anchor, SOURCE, "-w", "saida", expected=4)
    require("ABS-CAP-001" in denied, "Expected inspection grant denial")
    require("Runs: 0/16" in invoke(binary, anchor, "files", "status", SOURCE),
            "Denied inspection reserved journal history")
    output = invoke(binary, anchor, SOURCE, "-r", "entrada")
    columns = '["id", "nome", "idade", "ativo"]\n'
    preview = ('"id"\t"nome"\t"idade"\t"ativo"\n'
               '"00001"\t"João & Ana"\t21\ttrue\n'
               'Rows: 1 (showing 1)\n')
    require(output == '["Clientes", "Outra"]\n' + columns + preview + columns + preview,
            "Real document preview differs from the simulated contract")
    for name, data in inputs.items():
        require((anchor / "project/entrada" / name).read_bytes() == data, "Inspection modified input")
    require(not any((anchor / "project/saida").iterdir()), "Inspection created output")
    status = invoke(binary, anchor, "files", "status", SOURCE)
    require("Run #1: sealed-completed" in status, "Inspection history not sealed")
    require(status.count("fs.read: confirmed") == 4 and "fs.write.new" not in status,
            "Inspection must record only its four reads")
    bad = fixture(root, "inspect-corrupt", 'inspect doc from: "entrada/clientes.xlsx"\nshow doc sheets\n')
    corrupt = inputs["clientes.xlsx"] + b"trailing"
    path = bad / "project/entrada/clientes.xlsx"
    path.write_bytes(corrupt)
    invoke(binary, bad, "files", "init", SOURCE)
    error = invoke(binary, bad, SOURCE, "-r", "entrada", expected=3)
    require("ABS-RUN-008" in error, "Expected malformed document rejection")
    require(path.read_bytes() == corrupt, "Malformed document modified")
    status = invoke(binary, bad, "files", "status", SOURCE)
    require("Run #1: sealed-stopped" in status and "#1 fs.read: confirmed" in status
            and "fs.write.new" not in status, "Malformed inspection journal mismatch")
    print("PASS: real document inspection, read-only grant, exact preview, preserved bytes and journal")


def smoke_archive(binary: Path, root: Path) -> None:
    anchor = fixture(root, "archive", 'read dados from: "entrada/dados.txt"\n')
    store = anchor / "run-journal"
    invoke(binary, anchor, "files", "init", SOURCE)
    for _ in range(16):
        invoke(binary, anchor, SOURCE, "-r", "entrada")
    originals = {
        f"run-{number:08}.bin": (store / f"run-{number:08}.bin").read_bytes()
        for number in range(1, 17)
    }
    status = invoke(binary, anchor, "files", "status", SOURCE)
    require("History: full" in status and "Runs: 16/16" in status, "Expected full history")
    denied = invoke(binary, anchor, SOURCE, "-r", "entrada", expected=3)
    require("ABS-RUN-003" in denied, "Expected bounded-history diagnostic")
    require(not (store / "run-00000017.bin").exists(), "Denied run was reserved")
    require("batch #1 archived" in invoke(binary, anchor, "files", "archive", SOURCE),
            "Archive confirmation missing")

    status = invoke(binary, anchor, "files", "status", SOURCE)
    for expected in ("Runs: 0/16", "Archived batches: 1/16", "Archived runs: 16"):
        require(expected in status, f"Missing archived status: {expected}")
    marker = store / "archive-00000001.bin"
    require(marker.is_file(), "Archive marker missing")
    archive = marker.read_bytes()
    require(bool(archive), "Archive marker empty")
    invoke(binary, anchor, SOURCE, "-r", "entrada")
    status = invoke(binary, anchor, "files", "status", SOURCE)
    for expected in (
        "History: available",
        "Runs: 1/16",
        "Run #1: sealed-completed (archived)",
        "Run #17: sealed-completed",
    ):
        require(expected in status, f"Missing continuation status: {expected}")
    require((store / "run-00000017.bin").is_file(), "New run ID missing")
    require(marker.read_bytes() == archive, "Archive unexpectedly changed")
    for name, original in originals.items():
        require((store / name).read_bytes() == original, f"Original changed: {name}")
    print("PASS: explicit archive, full-history rejection and monotonic run IDs")


def main() -> None:
    root = Path(__file__).resolve().parents[2]
    executable = "absoluta.exe" if os.name == "nt" else "absoluta"
    binary = (root / "target" / "release" / executable).resolve(strict=True)
    temp_dir = Path(tempfile.mkdtemp(prefix="absoluta-ci-"))
    try:
        smoke_read_write(binary, temp_dir)
        smoke_csv(binary, temp_dir)
        smoke_json(binary, temp_dir)
        smoke_xlsx(binary, temp_dir, root)
        smoke_inspect(binary, temp_dir, root)
        smoke_archive(binary, temp_dir)
    except Exception:
        print(f"Smoke test failed; synthetic fixture retained at {temp_dir}", flush=True)
        raise
    print("All experimental filesystem smoke checks passed.")


if __name__ == "__main__":
    main()
