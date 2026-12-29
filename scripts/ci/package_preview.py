"""Create private review ZIPs; no installer, publication or external upload."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory
from zipfile import ZipFile, ZIP_DEFLATED

from vscode_package import build_vsix, EXTENSION, VSIX, ICON

ROOT = Path(__file__).resolve().parents[2]
LICENSE_FILES = ("LICENSE-MIT", "LICENSE-APACHE")


def notice_name(relative):
    # Preserve source package attribution files, including nested dual-license
    # files and bundled third-party notices. Check any unusual layouts before
    # public redistribution: this inventory is not a legal compatibility review.
    name = relative.name.lower()
    return (name.startswith(("license", "licence", "copying", "copyright", "notice", "unlicense", "third-party", "third_party", "authors", "credits", "attribution", "readme"))
            or any(part.lower() in {"licenses", "licences", "notices", "legal"} for part in relative.parts))


def collect_notices(metadata, dest):
    packages = json.loads(metadata.read_text(encoding="utf-8"))["packages"]
    inventory = []
    for pkg in sorted(packages, key=lambda p: (p["name"], p["version"])):
        if not pkg.get("source"):
            continue
        root = Path(pkg["manifest_path"]).parent
        if not root.is_dir() or not (pkg.get("license") or pkg.get("license_file")):
            raise RuntimeError("dependency metadata incomplete: " + pkg["name"])
        package_dir = dest / "third-party" / (pkg["name"] + "-" + pkg["version"])
        files = []
        declared = pkg.get("license_file")
        for path in root.rglob("*"):
            if path.is_symlink() or not path.is_file():
                continue
            rel = path.relative_to(root)
            if not (notice_name(rel) or (declared and rel.as_posix() == declared)):
                continue
            target = package_dir / rel
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(path, target)
            files.append(rel.as_posix())
        inventory.append({"name": pkg["name"], "version": pkg["version"],
                          "license": pkg.get("license"), "license_file": declared,
                          "notices_copied": sorted(files), "review_required": not bool(files)})
    (dest / "THIRD-PARTY.json").write_text(json.dumps(inventory, indent=2) + "\n", encoding="utf-8")
    return inventory


def collect_toolchain_notices(dest):
    """Preserve the installed Rust distribution's own runtime attribution.

    The library copyright document may reference companion license files.
    If the toolchain only has the whole-toolchain report, retain that instead.
    Missing material fails the distribution candidate rather than inventing it.
    """
    sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
    source = sysroot / "share" / "doc" / "rust"
    target = dest / "third-party" / "rust-toolchain"
    target.mkdir(parents=True)
    for filename in ("LICENSE-MIT", "LICENSE-APACHE", "COPYRIGHT", "COPYRIGHT.html",
                     "COPYRIGHT-library.html"):
        if (source / filename).is_file():
            shutil.copyfile(source / filename, target / filename)
    if (source / "licenses").is_dir():
        shutil.copytree(source / "licenses", target / "licenses")
    if not ((target / "COPYRIGHT-library.html").is_file()
            or (target / "COPYRIGHT.html").is_file()):
        raise RuntimeError("Rust toolchain copyright report missing")
    # Minimal profiles may ship the complete license texts inside COPYRIGHT.html
    # or in its companion directory, rather than two top-level files.
    (target / "TOOLCHAIN.txt").write_text(
        subprocess.check_output(["rustc", "-Vv"], text=True), encoding="utf-8")
    return sorted(p.relative_to(target).as_posix() for p in target.rglob("*") if p.is_file())


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--binary", type=Path, required=True)
    p.add_argument("--metadata", type=Path, required=True)
    p.add_argument("--platform", choices=("windows-x86_64", "linux-x86_64"), required=True)
    p.add_argument("--mode", choices=("standard", "experimental"), required=True)
    p.add_argument("--output", type=Path, required=True)
    p.add_argument("--include-toolchain-notices", action="store_true")
    args = p.parse_args()
    output = args.output.resolve()
    output.parent.mkdir(parents=True, exist_ok=True)
    binary = args.binary.resolve(strict=True)
    expected = "absoluta.exe" if args.platform.startswith("windows") else "absoluta"
    if binary.name != expected:
        raise RuntimeError("unexpected binary name")
    help_text = subprocess.check_output([str(binary), "--help"], text=True)
    if ("files init" in help_text) != (args.mode == "experimental"):
        raise RuntimeError("wrong build mode")
    with TemporaryDirectory() as temp:
        directory = Path(temp)
        shutil.copy2(binary, directory / expected)
        for name in (*LICENSE_FILES, "README.md", "README.pt-BR.md", "SECURITY.md"):
            shutil.copyfile(ROOT / name, directory / name)
        shutil.copyfile(ROOT / "docs/ABSOLUTA_MANUAL.html", directory / "ABSOLUTA_MANUAL.html")
        if (ROOT / "docs/INSTALL.md").is_file():
            shutil.copyfile(ROOT / "docs/INSTALL.md", directory / "INSTALL.md")
        shutil.copytree(ROOT / "examples", directory / "examples")
        build_vsix(ROOT, directory / VSIX)
        logo = EXTENSION / "icons/absoluta-file.png"
        (directory / logo).parent.mkdir(parents=True)
        shutil.copyfile(ROOT / logo, directory / logo)
        assets = [VSIX, logo.as_posix()]
        # Keep the README's relative visual assets available in portable packages.
        media = Path("docs/media")
        shutil.copytree(ROOT / media, directory / media)
        assets.extend(path.relative_to(directory).as_posix()
                      for path in sorted((directory / media).rglob("*.webp")))
        if args.platform.startswith("windows"):
            shutil.copyfile(ROOT / "packaging/windows" / ICON, directory / ICON)
            assets.append(ICON)
        inventory = collect_notices(args.metadata, directory)
        toolchain = collect_toolchain_notices(directory) if args.include_toolchain_notices else []
        info = {"commit": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
                "version": subprocess.check_output([str(binary), "--version"], text=True).strip(),
                "platform": args.platform, "mode": args.mode, "binary_sha256": sha(binary),
                "status": "private candidate, not a signed public release",
                "asset_sha256": {name: sha(directory / name) for name in assets},
                "third_party_review_required": True, "rust_toolchain_notices": toolchain}
        (directory / "BUILD.json").write_text(json.dumps(info, indent=2) + "\n", encoding="utf-8")
        (directory / "LEIA-ME.txt").write_text(
            "Absoluta 0.1.0 — pré-alpha, candidato de distribuição.\n"
            "Abra ABSOLUTA_MANUAL.html. Extraia em pasta própria e use o executável\n"
            "no terminal com examples/core/first_program.abs. No Linux, se necessário,\n"
            "chmod +x absoluta. Não é instalador assinado, sandbox ou release estável.\n"
            "A variante experimental permite efeitos explicitamente autorizados.\n"
            "Para começar, execute programas confiáveis ou use simulate com fixtures.\n",
            encoding="utf-8")
        # The ZIP carries the executable mode on Unix.
        with ZipFile(output, "x", compression=ZIP_DEFLATED) as zip_:
            for path in sorted(directory.rglob("*")):
                if path.is_file():
                    zip_.write(path, path.relative_to(directory).as_posix())
        with ZipFile(output) as zip_:
            if zip_.testzip() is not None or hashlib.sha256(zip_.read(expected)).hexdigest() != info["binary_sha256"]:
                raise RuntimeError("ZIP integrity check failed")
        output.with_suffix(".zip.sha256").write_text(sha(output) + "  " + output.name + "\n", encoding="ascii")
        print(f"{args.platform} / {args.mode}: packed {len(inventory)} dependency declarations; public notice review pending")


if __name__ == "__main__":
    main()
