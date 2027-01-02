"""Verify and unpack the project's own preview ZIP; create Linux tar.gz."""
import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import subprocess
import tarfile
import zipfile

from vscode_package import EXTENSION, VSIX, ICON


def sha(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def reject_local_operator_members(names):
    """The opt-in backend example/ZIP/runbook must not enter a CLI package."""
    for name in names:
        # Check every component, including nested files and case aliases.
        for part in name.replace("\\", "/").split("/"):
            part = part.casefold()
            if part in ("domain_http", "domain_http.exe", "operacao.md") or part.startswith("absoluta-loopback-fixture-"):
                raise ValueError("local operator candidate in CLI distribution")


def extract_verified(archive, target, mode, commit):
    expected_hash = archive.with_suffix(".zip.sha256").read_text("ascii").split()[0]
    if sha(archive) != expected_hash:
        raise ValueError("archive checksum mismatch")
    with zipfile.ZipFile(archive) as z:
        names = z.namelist()
        reject_local_operator_members(names)
        if len(names) != len(set(n.casefold() for n in names)):
            raise ValueError("ambiguous archive member")
        for name in names:
            p = PurePosixPath(name)
            if p.is_absolute() or "\\" in name or ":" in name or ".." in p.parts:
                raise ValueError("unsafe archive member")
        if z.testzip() is not None:
            raise ValueError("ZIP CRC failed")
        info = json.loads(z.read("BUILD.json"))
        if info["mode"] != mode or info["commit"] != commit:
            raise ValueError("wrong build provenance")
        target.mkdir(parents=True, exist_ok=False)
        z.extractall(target)
    binary = target / ("absoluta.exe" if info["platform"].startswith("windows") else "absoluta")
    if sha(binary) != info["binary_sha256"]:
        raise ValueError("binary checksum mismatch")
    assets = [VSIX, (EXTENSION / "icons/absoluta-file.png").as_posix()]
    if binary.suffix == ".exe":
        assets.append(ICON)
    for name in assets:
        path = target / name
        if not path.is_file() or sha(path) != info.get("asset_sha256", {}).get(name):
            raise ValueError(f"asset checksum mismatch: {name}")
    for name in ("LICENSE-MIT", "LICENSE-APACHE", "THIRD-PARTY.json", "ABSOLUTA_MANUAL.html"):
        if not (target / name).is_file():
            raise ValueError(f"missing {name}")
    for file in info.get("rust_toolchain_notices", []):
        if not (target / "third-party" / "rust-toolchain" / file).is_file():
            raise ValueError("missing Rust toolchain attribution")
    inventory = json.loads((target / "THIRD-PARTY.json").read_text("utf-8"))
    for item in inventory:
        for file in item["notices_copied"]:
            if not (target / "third-party" / (item["name"] + "-" + item["version"]) / file).is_file():
                raise ValueError("missing attribution")
    if binary.suffix != ".exe":
        binary.chmod(0o755)
    return binary


def smoke(binary, mode):
    binary = binary.resolve()
    folder = binary.parent
    version = subprocess.check_output([str(binary), "--version"], text=True, cwd=folder)
    assert "0.1.0" in version, version
    help_text = subprocess.check_output([str(binary), "--help"], text=True, cwd=folder)
    assert ("files init" in help_text) == (mode == "experimental")
    subprocess.run([str(binary), "examples/core/first_program.abs"], check=True, cwd=folder)
    subprocess.run([str(binary), "simulate", "examples/data/ai_classify_simulation.abs",
                    "--with", "examples/simulations/chamados-ai.toml"], check=True, cwd=folder)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--zip", required=True, type=Path)
    p.add_argument("--extract", required=True, type=Path)
    p.add_argument("--mode", required=True, choices=("standard", "experimental"))
    p.add_argument("--commit", required=True)
    p.add_argument("--tar", type=Path)
    a = p.parse_args()
    binary = extract_verified(a.zip, a.extract, a.mode, a.commit)
    smoke(binary, a.mode)
    if a.tar:
        if binary.suffix == ".exe":
            raise ValueError("Linux package only")
        with tarfile.open(a.tar, "x:gz") as t:
            t.add(a.extract, arcname=a.tar.name.removesuffix(".tar.gz"))
        a.tar.with_name(a.tar.name + ".sha256").write_text(
            sha(a.tar) + "  " + a.tar.name + "\n", encoding="ascii")
        # Read the actual tarball and verify the preserved executable mode/hash.
        with tarfile.open(a.tar, "r:gz") as t:
            reject_local_operator_members(t.getnames())
            member = t.getmember(a.tar.name.removesuffix(".tar.gz") + "/absoluta")
            assert member.isfile() and member.mode & 0o111
            with t.extractfile(member) as stream:
                assert hashlib.file_digest(stream, "sha256").hexdigest() == sha(binary)
    print("Verified package, hashes, provenance and executable smoke:", a.mode)


if __name__ == "__main__":
    main()
