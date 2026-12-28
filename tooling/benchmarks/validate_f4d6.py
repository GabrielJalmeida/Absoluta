"""Run the pre-benchmark regression gate, with brief stdout and full logs."""
import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
EXPERIMENTAL = ["--features", "absoluta-cli/experimental-files"]
LOCKED = ["--locked", "--offline"]
POC = ["--manifest-path", "tooling/xlsx-poc/Cargo.toml"]
RESULT = re.compile(r"test result: (?:ok|FAILED)\.\s+(\d+) passed;\s+(\d+) failed;\s+(\d+) ignored")


def steps():
    yield "fmt_workspace", ["cargo", "fmt", "--all", "--", "--check"]
    yield "fmt_poc", ["cargo", "fmt", *POC, "--", "--check"]
    yield "check_workspace", ["cargo", "check", "--workspace", *LOCKED]
    yield "check_experimental", ["cargo", "check", "--workspace", *EXPERIMENTAL, *LOCKED]
    for name, flags in (("workspace", ["--workspace"]), ("experimental", ["--workspace", *EXPERIMENTAL]),
                        ("poc", POC)):
        yield "clippy_" + name, ["cargo", "clippy", *flags, "--all-targets", *LOCKED, "--", "-D", "warnings"]
    for name, flags in (("debug", []), ("release", ["--release"]),
                        ("debug_experimental", EXPERIMENTAL), ("release_experimental", ["--release", *EXPERIMENTAL])):
        yield "test_" + name, ["cargo", "test", "--workspace", *flags, *LOCKED, "--quiet"]
    for name, flags in (("poc_debug", []), ("poc_release", ["--release"])):
        yield "test_" + name, ["cargo", "test", *POC, *flags, *LOCKED, "--quiet"]
    yield "python_data", [sys.executable, "-B", "-m", "unittest", "discover", "-s", "tooling/benchmarks", "-p", "test_data*.py", "-v"]
    yield "build_release", ["cargo", "build", "-p", "absoluta-cli", "--features", "experimental-files", "--release", *LOCKED]
    yield "smoke", [sys.executable, "-B", "scripts/ci/smoke_files.py"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--logs", required=True, type=Path)
    args = parser.parse_args()
    logs = args.logs.resolve()
    logs.mkdir(parents=True, exist_ok=False)
    report = {"complete": False, "steps": []}
    try:
        for name, command in steps():
            path = logs / (name + ".log")
            with path.open("wb") as out:
                result = subprocess.run(command, cwd=ROOT, stdout=out, stderr=subprocess.STDOUT)
            record = {"name": name, "exit": result.returncode, "command": command}
            if name.startswith("test_"):
                values = RESULT.findall(path.read_text(encoding="utf-8", errors="replace"))
                counts = [sum(int(m[i]) for m in values) for i in range(3)]
                record.update(zip(("passed", "failed", "ignored"), counts))
                if not values or not counts[0] or counts[1]:
                    record["invalid_test_summary"] = True
            report["steps"].append(record)
            print(name + ": " + (f"{record['passed']} passed, {record['failed']} failed, "
                                  f"{record['ignored']} ignored; " if "passed" in record else "")
                  + f"exit {result.returncode}", flush=True)
            if result.returncode or record.get("invalid_test_summary"):
                print(path.read_text(encoding="utf-8", errors="replace")[-4000:])
                raise RuntimeError(f"validation failed: {name}")
        report["complete"] = True
    finally:
        (logs / "summary.json").write_text(json.dumps(report, indent=2), encoding="utf-8")
    print("Validation complete:", logs / "summary.json")


if __name__ == "__main__":
    main()
