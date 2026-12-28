"""Readable inventory of declarations; not a legal compatibility determination."""
import json
from pathlib import Path
import sys


def main():
    metadata = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
    packages = metadata["packages"]
    if not packages:
        raise RuntimeError("missing package inventory")
    for pkg in sorted(packages, key=lambda item: (item["name"], item["version"])):
        license_ = pkg.get("license") or pkg.get("license_file")
        if pkg.get("source") and not license_:
            raise RuntimeError(f"missing external package license declaration: {pkg['name']}")
        print(f"{pkg['name']} {pkg['version']} {license_ or '(workspace)'}")


if __name__ == "__main__":
    main()
