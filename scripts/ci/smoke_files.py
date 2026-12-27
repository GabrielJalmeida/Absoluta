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
        smoke_archive(binary, temp_dir)
    except Exception:
        print(f"Smoke test failed; synthetic fixture retained at {temp_dir}", flush=True)
        raise
    print("All experimental filesystem smoke checks passed.")


if __name__ == "__main__":
    main()
