#!/usr/bin/env python3
"""Run the generated TS client against the real loopback domain fixture."""

from __future__ import annotations

import os
from pathlib import Path
import re
import subprocess
import sys


def main() -> int:
    repository = Path(__file__).resolve().parents[2]
    executable = Path(
        os.environ.get(
            "ABSOLUTA_DOMAIN_HTTP_EXAMPLE",
            repository
            / "target"
            / "debug"
            / "examples"
            / ("domain_http.exe" if os.name == "nt" else "domain_http"),
        )
    )
    if not executable.is_file():
        print(f"domain fixture example not found: {executable}", file=sys.stderr)
        return 2

    server = subprocess.Popen(
        [str(executable)],
        cwd=repository,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    try:
        assert server.stdout is not None
        first = server.stdout.readline()
        match = re.search(r"http://(127\.0\.0\.1:\d+)", first)
        if not match:
            print(f"fixture did not publish a loopback address: {first!r}", file=sys.stderr)
            return 1
        env = os.environ.copy()
        env["ABSOLUTA_CANDIDATE_BASE_URL"] = f"http://{match.group(1)}"
        result = subprocess.run(
            ["node", "contracts/f6d4-candidate/client.test.ts"],
            cwd=repository,
            env=env,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=30,
            check=False,
        )
        return result.returncode
    finally:
        if server.poll() is None:
            try:
                assert server.stdin is not None
                server.stdin.write("\n")
                server.stdin.flush()
            except (BrokenPipeError, OSError):
                pass
            try:
                server.wait(timeout=10)
            except subprocess.TimeoutExpired:
                server.kill()
                server.wait(timeout=10)


if __name__ == "__main__":
    raise SystemExit(main())
