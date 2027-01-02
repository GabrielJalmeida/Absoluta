"""Build and smoke an opt-in, synthetic loopback operator candidate."""
import argparse
import hashlib
import http.client
import json
import pathlib
import queue
import re
import shutil
import socket
import stat
import subprocess
import tempfile
import threading
import time
import zipfile
from contextlib import contextmanager

from package_preview import ROOT, LICENSE_FILES, collect_notices, collect_toolchain_notices, sha

SCHEMA = "F6g-local-operator-v1"
RUNBOOK = "OPERACAO.md"
BINARY = {"linux-x86_64": "domain_http", "windows-x86_64": "domain_http.exe"}
STATUS = "experimental loopback fixture; not a signed release or production server"
READY = re.compile(r"Experimental Absoluta domain backend: http://127\.0\.0\.1:([1-9][0-9]{0,4})")
PRODUCT = {"id": 1, "nome": "caderno ficticio", "quantidade": 4}


def write_json(path, value):
    path.write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8")


def manifest(directory, platform, commit, toolchain):
    return {
        "schema": SCHEMA, "platform": platform, "commit": commit, "status": STATUS,
        "mode": "local-http-fixture",
        "binary": BINARY[platform], "rust_toolchain_notices": toolchain,
        "third_party_review_required": True,
        "members": {p.relative_to(directory).as_posix(): sha(p)
                    for p in sorted(directory.rglob("*")) if p.is_file()},
    }


def pack(directory, archive, platform, commit, toolchain):
    info = manifest(directory, platform, commit, toolchain)
    write_json(directory / "BUILD.json", info)
    with zipfile.ZipFile(archive, "x", compression=zipfile.ZIP_DEFLATED) as z:
        for path in sorted(directory.rglob("*")):
            if path.is_file():
                z.write(path, path.relative_to(directory).as_posix())
    archive.with_suffix(".zip.sha256").write_text(
        sha(archive) + "  " + archive.name + "\n", encoding="ascii")
    return info


def verify_extract(archive, target, platform, commit):
    # Internal candidate only: hashes establish consistency, not authenticity.
    checksum = archive.with_suffix(".zip.sha256").read_text("ascii").strip()
    if checksum != sha(archive) + "  " + archive.name:
        raise ValueError("archive checksum mismatch")
    with zipfile.ZipFile(archive) as z:
        entries = z.infolist()
        names = [entry.filename for entry in entries]
        if len(names) != len(set(n.casefold() for n in names)):
            raise ValueError("ambiguous archive member")
        for entry in entries:
            name = entry.filename
            posix = pathlib.PurePosixPath(name)
            # ZipInfo may normalize separators on Windows or truncate NULs.
            # Verify the original central-directory name before extraction.
            if (entry.orig_filename != name or chr(0) in entry.orig_filename or
                    posix.is_absolute() or posix.as_posix() != name or
                    any(part in ("", ".", "..") or part.endswith((".", " "))
                        for part in name.split("/")) or "\\" in name or ":" in name or
                    entry.is_dir() or stat.S_ISLNK(entry.external_attr >> 16)):
                raise ValueError("unsafe archive member")
        if z.testzip() is not None:
            raise ValueError("ZIP CRC failure")
        info = json.loads(z.read("BUILD.json"))
        if (info.get("schema"), info.get("platform"), info.get("commit"),
                info.get("binary"), info.get("status"), info.get("mode")) != (
                SCHEMA, platform, commit, BINARY[platform], STATUS, "local-http-fixture"):
            raise ValueError("candidate provenance mismatch")
        members = info["members"]
        if set(names) != set(members) | {"BUILD.json"} or "BUILD.json" in members:
            raise ValueError("manifest membership mismatch")
        required = {BINARY[platform], RUNBOOK, "THIRD-PARTY.json", *LICENSE_FILES}
        if not required <= set(members):
            raise ValueError("required candidate member missing")
        if (not info["rust_toolchain_notices"] or
                not all("third-party/rust-toolchain/" + n in members
                        for n in info["rust_toolchain_notices"])):
            raise ValueError("toolchain notices missing")
        for name, digest in members.items():
            with z.open(name) as f:
                if hashlib.file_digest(f, "sha256").hexdigest() != digest:
                    raise ValueError("member checksum mismatch")
        # Do not mix candidate files with an existing installation.
        target.mkdir(parents=True, exist_ok=False)
        z.extractall(target)
    binary = target / BINARY[platform]
    if platform == "linux-x86_64":
        binary.chmod(0o755)
    if sha(binary) != info["members"][BINARY[platform]]:
        raise ValueError("extracted binary checksum mismatch")
    return binary, info


def port_from_line(line):
    match = READY.fullmatch(line.rstrip("\r\n"))
    if not match or not 0 < int(match.group(1)) <= 65535:
        raise ValueError("unexpected readiness line; expected fixed IPv4 loopback")
    return int(match.group(1))


def request(port, method, path, body=None):
    connection = http.client.HTTPConnection("127.0.0.1", port, timeout=8)
    try:
        payload = None if body is None else json.dumps(body).encode("utf-8")
        headers = {"Connection": "close", "Content-Length": str(len(payload or b""))}
        if payload is not None:
            headers["Content-Type"] = "application/json"
        connection.request(method, path, body=payload, headers=headers)
        response = connection.getresponse()
        raw = response.read(65537)
        if len(raw) > 65536:
            raise ValueError("oversized fixture response")
        return response.status, json.loads(raw)
    finally:
        connection.close()


def check(port, method, path, body, status, expected, observations):
    actual = request(port, method, path, body)
    if actual != (status, expected):
        raise RuntimeError(f"fixture contract mismatch: {method} {path}, status {actual[0]}")
    observations.append({"method": method, "path": path, "status": status})


def refused(port):
    start = time.perf_counter_ns()
    try:
        with socket.create_connection(("127.0.0.1", port), timeout=5):
            raise RuntimeError("listener still accepting after process exit")
    except ConnectionRefusedError:
        return time.perf_counter_ns() - start


@contextmanager
def running_fixture(binary, workdir):
    started = time.perf_counter_ns()
    with subprocess.Popen([str(binary.resolve())], cwd=workdir, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
                          encoding="utf-8") as process:
        ready = queue.Queue(maxsize=1)

        def read_ready():
            try:
                ready.put(tuple(process.stdout.readline(4096) for _ in range(3)))
            except Exception as exc:
                ready.put(exc)

        reader = threading.Thread(target=read_ready, daemon=True)
        reader.start()
        try:
            lines = ready.get(timeout=15)
            reader.join(timeout=1)
            if isinstance(lines, Exception):
                raise lines
            port = port_from_line(lines[0])
            if not lines[1].startswith("GET /health; POST ") or lines[2].strip() != "Press Enter to stop.":
                raise ValueError("operator instructions missing")
            startup = time.perf_counter_ns() - started
            yield process, port, startup
        finally:
            if process.poll() is None:
                process.kill()
                process.wait(timeout=5)
            reader.join(timeout=1)


def stop_fixture(fixture, stop, observations):
    process, port, startup = fixture
    stopped = time.perf_counter_ns()
    # Newline and EOF exercise the existing example only; no new flags.
    _, stderr = process.communicate(input="" if stop == "eof" else "\n", timeout=15)
    shutdown = time.perf_counter_ns() - stopped
    if process.returncode != 0 or stderr:
        raise RuntimeError("fixture did not exit cleanly")
    return {"startup_ns": startup, "shutdown_ns": shutdown,
            "post_exit_refused_ns": refused(port), "exit_code": process.returncode,
            "stop": stop, "observations": observations}


def session(binary, workdir, restart):
    with running_fixture(binary, workdir) as fixture:
        _, port, _ = fixture
        observations = []
        check(port, "GET", "/health", None, 200, {"status": "ok"}, observations)
        check(port, "POST", "/produtos/listar", [], 200, [], observations)
        if not restart:
            check(port, "POST", "/produtos/criar", [PRODUCT], 200,
                  {"ok": [PRODUCT]}, observations)
            check(port, "POST", "/produtos/criar", [PRODUCT], 200,
                  {"fail": "produto duplicado"}, observations)
            check(port, "POST", "/produto", [{"id": 1}], 400,
                  {"error": "input"}, observations)
            changed = dict(PRODUCT, quantidade=7)
            check(port, "POST", "/produtos/atualizar", [changed], 200,
                  {"ok": [changed]}, observations)
            check(port, "POST", "/produtos/listar", [], 200, [changed], observations)
        return stop_fixture(fixture, "eof" if restart else "enter", observations)


def peer_isolation(binary, workdir):
    """Two concurrent local processes, same synthetic ID and distinct catalogs."""
    with running_fixture(binary, workdir) as first:
        with running_fixture(binary, workdir) as second:
            _, left, _ = first
            _, right, _ = second
            if left == right:
                raise RuntimeError("concurrent fixtures share listener address")
            left_obs, right_obs = [], []
            left_product = PRODUCT
            right_product = dict(PRODUCT, nome="segundo catalogo ficticio", quantidade=9)
            for port, obs in ((left, left_obs), (right, right_obs)):
                check(port, "GET", "/health", None, 200, {"status": "ok"}, obs)
                check(port, "POST", "/produtos/listar", [], 200, [], obs)
            # Both are active and write the same ID with distinct data.
            check(left, "POST", "/produtos/criar", [left_product], 200,
                  {"ok": [left_product]}, left_obs)
            check(right, "POST", "/produtos/criar", [right_product], 200,
                  {"ok": [right_product]}, right_obs)
            check(left, "POST", "/produtos/listar", [], 200, [left_product], left_obs)
            check(right, "POST", "/produtos/listar", [], 200, [right_product], right_obs)
            left_result = stop_fixture(first, "enter", left_obs)
            check(right, "GET", "/health", None, 200, {"status": "ok"}, right_obs)
            check(right, "POST", "/produtos/listar", [], 200, [right_product], right_obs)
            right_result = stop_fixture(second, "eof", right_obs)
            return {"distinct_listeners": True, "same_id_distinct_catalogs": True,
                    "survivor_after_peer_exit": True, "sessions": [left_result, right_result]}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--binary", type=pathlib.Path, required=True)
    p.add_argument("--metadata", type=pathlib.Path, required=True)
    p.add_argument("--platform", choices=BINARY, required=True)
    p.add_argument("--output", type=pathlib.Path, required=True)
    args = p.parse_args()
    binary = args.binary.resolve(strict=True)
    if binary.name != BINARY[args.platform]:
        raise ValueError("unexpected example binary")
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=False)
    commit = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    archive = output / f"absoluta-loopback-fixture-{args.platform}.zip"
    with tempfile.TemporaryDirectory(prefix="abs-local-") as temp:
        root = pathlib.Path(temp)
        payload = root / "payload"
        payload.mkdir()
        shutil.copy2(binary, payload / binary.name)
        for name in LICENSE_FILES:
            shutil.copyfile(ROOT / name, payload / name)
        shutil.copyfile(ROOT / "docs/backend/F6G_4_LOCAL_OPERATOR.md", payload / RUNBOOK)
        collect_notices(args.metadata, payload)
        toolchain = collect_toolchain_notices(payload)
        pack(payload, archive, args.platform, commit, toolchain)
        extracted, info = verify_extract(archive, root / "extracted", args.platform, commit)
        # A clean working directory makes source-tree dependencies visible.
        workdir = root / "operator"
        workdir.mkdir()
        first = session(extracted, workdir, False)
        second = session(extracted, workdir, True)
        peers = peer_isolation(extracted, workdir)
        if list(workdir.iterdir()):
            raise RuntimeError("fixture wrote unexpected working-directory files")
    report = {"schema": SCHEMA, "commit": commit, "platform": args.platform,
              "archive": archive.name, "archive_sha256": sha(archive),
              "binary_sha256": info["members"][binary.name],
              "members": len(info["members"]), "sessions": [first, second], "peer_isolation": peers}
    write_json(output / "report.json", report)
    print("F6G_LOCAL_PACKAGE " + json.dumps(report), flush=True)


if __name__ == "__main__":
    main()
