"""Publication triage, not a comprehensive secret scanner.

Read Git objects, including reachable history, without checkout of old sources.
Do not print captured values, filenames, author emails or archive members.
"""
import argparse
import io
import json
import re
import subprocess
import zipfile
import zlib
from collections import Counter
from pathlib import Path

RULES = {
    "private-key": rb"-----BEGIN (?:RSA |EC |DSA |OPENSSH |ENCRYPTED )?PRIVATE KEY-----",
    "github-token": rb"\b(?:gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{35,})\b",
    "google-api-key": rb"\bAIza[0-9A-Za-z_-]{35}\b",
    "openai-like-key": rb"\bsk-(?:proj-|svcacct-)?[A-Za-z0-9_-]{30,}\b",
    "aws-access-key": rb"\b(?:AKIA|ASIA)[A-Z0-9]{16}\b",
    "credential-in-uri": rb"""https?://[^\s/:@<>"']{2,}:[^\s/@<>"']{6,}@""",
    "bearer-literal": rb"(?i)\bbearer[ \t]+[A-Za-z0-9_.-]{32,}",
}
PRIVACY = {
    "windows-user-path": rb"(?i)(?:[A-Z]:[\\/]|[A-Z]:\\\\)Users[\\/]+[A-Za-z0-9._-]+",
    "unix-home-path": rb"/(?:home|Users)/[A-Za-z0-9._-]+/",
}
PATTERNS = {name: re.compile(p) for name, p in (RULES | PRIVACY).items()}
MAX_BLOB = 32 * 1024 * 1024
MAX_EXPANDED = 32 * 1024 * 1024
MAX_ARCHIVE_ENTRIES = 2048


def inspect_bytes(data, depth=0):
    hits = {name for name, pattern in PATTERNS.items() if pattern.search(data)}
    limits = set()
    # Examine archives in memory without extraction; malformed XLSX fixtures
    # can be intentionally unreadable. Never execute content.
    if data.startswith(b"PK\x03\x04"):
        if depth >= 2:
            limits.add("archive-depth")
        else:
            try:
                with zipfile.ZipFile(io.BytesIO(data)) as archive:
                    members = archive.infolist()
                    if len(members) > MAX_ARCHIVE_ENTRIES or sum(x.file_size for x in members) > MAX_EXPANDED:
                        limits.add("archive-budget")
                    else:
                        for item in members:
                            if item.is_dir():
                                continue
                            try:
                                with archive.open(item) as stream:
                                    payload = stream.read(MAX_EXPANDED + 1)
                                if len(payload) > MAX_EXPANDED:
                                    limits.add("archive-budget")
                                    continue
                                found, skipped = inspect_bytes(payload, depth + 1)
                                hits.update(found)
                                limits.update(skipped)
                            except (OSError, ValueError, RuntimeError, zipfile.BadZipFile, NotImplementedError, zlib.error, EOFError):
                                limits.add("unreadable-archive-member")
            except (OSError, ValueError, RuntimeError, zipfile.BadZipFile, zlib.error, EOFError):
                limits.add("unreadable-archive")
    return hits, limits


def git(*args, input=None):
    return subprocess.run(["git", *args], input=input, stdout=subprocess.PIPE, check=True).stdout


def scan():
    if git("rev-parse", "--is-shallow-repository").strip() != b"false":
        raise RuntimeError("full history checkout required")
    head = git("rev-parse", "HEAD").decode().strip()
    refs = git("for-each-ref", "--format=%(refname)").splitlines()
    ids = git("rev-list", "--objects", "--all", "HEAD", "--no-object-names")
    records = git("cat-file", "--batch-check=%(objectname) %(objecttype) %(objectsize)", input=ids).splitlines()
    # Include commit messages (not automatically publishing the identities).
    findings, limitations, visited = [], [], Counter()
    with subprocess.Popen(["git", "cat-file", "--batch"], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
        for record in records:
            oid, typ, size = record.decode().split()
            if typ not in ("blob", "commit", "tag"):
                continue
            if int(size) > MAX_BLOB:
                limitations.append({"object": oid, "kind": "blob-budget"})
                continue
            proc.stdin.write((oid + "\n").encode())
            proc.stdin.flush()
            hdr = proc.stdout.readline().decode().split()
            if hdr != [oid, typ, size]:
                raise RuntimeError("unexpected git object")
            raw = proc.stdout.read(int(size))
            if len(raw) != int(size) or proc.stdout.read(1) != b"\n":
                raise RuntimeError("incomplete git object")
            visited[typ] += 1
            hits, limits = inspect_bytes(raw)
            for name in sorted(hits):
                findings.append({"object": oid, "rule": name, "class": "secret-candidate" if name in RULES else "privacy-review"})
            for kind in sorted(limits):
                limitations.append({"object": oid, "kind": kind})
        proc.stdin.close()
        if proc.wait() != 0:
            raise RuntimeError("git object scan failed")
    return {"head": head, "ref_count": len(refs), "visited": dict(visited),
            "findings": findings, "limitations": limitations,
            "scope": "reachable objects from locally available refs and HEAD; no hosted issues/PR text, secrets, artifacts, reflogs or remote-only refs",
            "result": "manual-review-required"}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    report = scan()
    with args.output.open("x", encoding="utf-8") as f:
        json.dump(report, f, indent=2)
    counts = Counter(x["class"] for x in report["findings"])
    print("Objects scanned:", report["visited"])
    print("Secret candidates:", counts["secret-candidate"], "| privacy candidates:", counts["privacy-review"],
          "| scan limitations:", len(report["limitations"]))
    # This job is informational until reviewed; publication is a separate
    # explicit manual gate. A secret candidate makes the job fail closed.
    return 1 if counts["secret-candidate"] else 0


if __name__ == "__main__":
    raise SystemExit(main())
