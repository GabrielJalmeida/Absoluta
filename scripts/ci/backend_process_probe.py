"""E4.4a: experimental direct-child lifecycle, not a production sandbox.

Only the operator supplies a fixed command. Request data never selects a
command, mode, path, environment, source, or authority.
"""
import argparse
import dataclasses
import hashlib
import json
import math
import os
import pathlib
import platform
import subprocess
import threading
import time

MAX_REQUEST = 64 * 1024
MAX_RESPONSE = 256 * 1024
POLL = 0.002
CLEANUP = 3.0


@dataclasses.dataclass(frozen=True)
class Outcome:
    status: str
    body: bytes | None
    spawned: bool
    reaped: bool
    exit_code: int | None
    observed_bytes: int | None
    elapsed_ns: int


class Reader:
    def __init__(self, stream, limit, first_output):
        self.stream = stream
        self.limit = limit
        self.first_output = first_output
        self.buffer = bytearray()
        self.overflow = threading.Event()
        self.failed = threading.Event()
        self.done = threading.Event()

    def run(self):
        try:
            with self.stream:
                while True:
                    # One sentinel byte is sufficient to prove overflow.
                    chunk = self.stream.read(min(8192, self.limit + 1 - len(self.buffer)))
                    if not chunk:
                        break
                    self.buffer.extend(chunk)
                    if self.first_output is not None:
                        self.first_output.set()
                    if len(self.buffer) > self.limit:
                        self.overflow.set()
                        break
        except (OSError, ValueError, MemoryError):
            self.failed.set()
        finally:
            self.done.set()


class Writer:
    def __init__(self, stream, body):
        self.stream = stream
        self.body = body
        self.failed = threading.Event()
        self.done = threading.Event()

    def run(self):
        try:
            with self.stream:
                remaining = memoryview(self.body)
                while remaining:
                    count = self.stream.write(remaining)
                    if not count:
                        raise OSError("incomplete pipe write")
                    remaining = remaining[count:]
        except (OSError, ValueError, MemoryError):
            self.failed.set()
        finally:
            self.done.set()


class AdmissionRejected(Exception):
    """A trusted pre-input admission callback failed."""


def supervise(command, body, deadline, cancel, *, response_limit=MAX_RESPONSE,
              first_output=None, admission=None, monitor=None):
    """Run one trusted direct child; return bytes only after clean completion.

    The caller supplies an absolute parent monotonic deadline (before spawn).
    Spawn/kill can themselves block; cleanup is a separate bounded wait.
    Only the response buffer, not interpreter/OS/pipe memory, is bounded here.
    The trusted worker must not spawn descendants or transfer pipe handles.
    Optional admission is an operator-only callback run after spawn and
    before any input is sent. The worker must wait for input before work;
    this does not constrain initialization before admission. Optional trusted
    monitor runs while active; unknown result or error fails closed.
    """
    started = time.monotonic_ns()
    if not isinstance(body, bytes) or type(response_limit) is not int or response_limit < 0:
        raise ValueError("invalid trusted probe configuration")
    if not math.isfinite(deadline):
        raise ValueError("finite absolute deadline required")
    limit = min(response_limit, MAX_RESPONSE)

    def stopped():
        if cancel.is_set():
            return "cancelled"
        if time.monotonic() >= deadline:
            return "deadline"
        return None

    def early(status):
        return Outcome(status, None, False, False, None, None,
                       time.monotonic_ns() - started)

    reason = stopped()
    if reason is not None:
        return early(reason)
    if len(body) > MAX_REQUEST:
        return early("input_limit")
    try:
        child = subprocess.Popen(
            command, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL, bufsize=0, shell=False, close_fds=True,
        )
    except (OSError, ValueError):
        return early("spawn_failed")

    reader = None
    writer = None
    threads = [None, None]
    started_flags = [False, False]
    status = "supervisor_failed"
    exit_code = None
    reaped = False
    try:
        if admission is not None:
            try:
                admission(child)
            except Exception:
                raise AdmissionRejected from None
        reason = stopped()
        if reason is not None:
            status = reason
        else:
            reader = Reader(child.stdout, limit, first_output)
            writer = Writer(child.stdin, body)
            threads[0] = threading.Thread(target=reader.run, daemon=True)
            threads[1] = threading.Thread(target=writer.run, daemon=True)
            for index, worker in enumerate(threads):
                worker.start()
                started_flags[index] = True
            while True:
                reason = stopped()
                if reason is not None:
                    status = reason
                    break
                if monitor is not None:
                    try:
                        monitor_status = monitor(child)
                    except Exception:
                        status = "monitor_failed"
                        break
                    if monitor_status is not None:
                        status = ("cpu_limit" if monitor_status == "cpu_limit"
                                  else "monitor_failed")
                        break
                if reader.overflow.is_set():
                    status = "output_limit"
                    break
                if reader.failed.is_set():
                    status = "output_io"
                    break
                code = child.poll()
                if code is not None and code != 0:
                    status = "worker_failed"
                    break
                if writer.failed.is_set():
                    status = "input_io"
                    break
                if code == 0 and reader.done.is_set() and writer.done.is_set():
                    status = "ok"
                    break
                time.sleep(max(0.0, min(POLL, deadline - time.monotonic())))
    except AdmissionRejected:
        status = "admission_failed"
    except (OSError, RuntimeError, ValueError, MemoryError):
        status = "supervisor_failed"
    finally:
        # Do not close a pipe owned by a blocked I/O thread. Killing the
        # direct child releases its pipe ends; join only after kill/wait.
        cleanup_end = time.monotonic() + CLEANUP
        try:
            if child.poll() is None:
                child.kill()
        except OSError:
            pass
        try:
            exit_code = child.wait(timeout=max(0.0, cleanup_end - time.monotonic()))
            reaped = True
        except (subprocess.TimeoutExpired, OSError):
            status = "cleanup_failed"
        for worker, started_flag, stream in zip(
                threads, started_flags, (child.stdout, child.stdin)):
            if started_flag:
                worker.join(timeout=max(0.0, cleanup_end - time.monotonic()))
                if worker.is_alive():
                    status = "cleanup_failed"
            else:
                try:
                    stream.close()
                except OSError:
                    status = "cleanup_failed"
    observed = (len(reader.buffer) if reader is not None
                and (threads[0] is None or not threads[0].is_alive()) else None)
    # A race between reader/writer completion and the polling loop must never
    # turn overflow, I/O failure or an observed cancellation into success.
    if status == "ok":
        if not reaped or exit_code != 0 or observed is None:
            status = "cleanup_failed"
        elif (reason := stopped()) is not None:
            status = reason
        elif reader.overflow.is_set() or observed > limit:
            status = "output_limit"
        elif reader.failed.is_set():
            status = "output_io"
        elif writer.failed.is_set():
            status = "input_io"
    return Outcome(status, bytes(reader.buffer) if status == "ok" else None,
                   True, reaped, exit_code, observed, time.monotonic_ns() - started)


def summary(result):
    # No payload, exception text, command, environment, or filesystem path.
    return {key: value for key, value in dataclasses.asdict(result).items() if key != "body"}


def require(result, status, expected=None):
    if result.status != status or result.body != expected or not result.spawned or not result.reaped:
        raise AssertionError("probe outcome mismatch: " + json.dumps(summary(result)))


def real_probes(binary, rows):
    """Actual Rust worker plus deterministic synthetic fault modes."""
    def run(name, mode, body=b"", seconds=5):
        result = supervise((str(binary), mode), body, time.monotonic() + seconds,
                           threading.Event())
        rows[name] = summary(result)
        return result

    require(run("invoke", "invoke", b"[6,7]"), "ok", b"42")
    require(run("invalid", "invoke", b"[6,{}]"), "worker_failed")
    failed = run("partial_failure", "fail")
    require(failed, "worker_failed")
    assert failed.observed_bytes > 0
    overflow = run("overflow", "overrun")
    require(overflow, "output_limit")
    assert overflow.observed_bytes == MAX_RESPONSE + 1
    hung = run("deadline_blocked_input", "hang", b" " * MAX_REQUEST, seconds=2)
    require(hung, "deadline")
    assert hung.observed_bytes > 0

    # Wait for the blocked worker to actually emit its fixed marker before
    # invoking the independent neighbor. No sleep-based assumption of overlap.
    emitted = threading.Event()
    cancel = threading.Event()
    returned = []

    def blocked():
        returned.append(supervise((str(binary), "hang"), b"", time.monotonic() + 15,
                                  cancel, first_output=emitted))

    thread = threading.Thread(target=blocked, daemon=True)
    thread.start()
    try:
        assert emitted.wait(5), "blocked worker did not reach synthetic mode"
        assert thread.is_alive()
        require(run("neighbor", "invoke", b"[3,5]"), "ok", b"15")
        assert thread.is_alive(), "no live blocked worker at neighbor completion"
    finally:
        cancel.set()
        thread.join(8)
        if len(returned) == 1:
            rows["cancel_blocked"] = summary(returned[0])
    assert not thread.is_alive() and len(returned) == 1
    require(returned[0], "cancelled")
    assert returned[0].observed_bytes > 0
    require(run("recovery", "invoke", b"[4,4]"), "ok", b"16")
    return rows


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=pathlib.Path, default=pathlib.Path(
        "target/release/examples/backend_process_worker" + (".exe" if os.name == "nt" else "")))
    parser.add_argument("--output", type=pathlib.Path, required=True)
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    rows = {}
    report = {
        "protocol": "E4.4a-v1",
        "git_sha": subprocess.check_output(("git", "rev-parse", "HEAD"), text=True).strip(),
        "platform": platform.platform(), "runner_os": os.environ.get("RUNNER_OS"),
        "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
        "supervisor_sha256": hashlib.sha256(pathlib.Path(__file__).read_bytes()).hexdigest(),
        "complete": False, "scenarios": rows,
        "note": "synthetic direct child only; elapsed includes spawn and cleanup; no physical quota",
    }
    try:
        real_probes(binary, rows)
        report["complete"] = True
    finally:
        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        print(json.dumps(report, separators=(",", ":")))


if __name__ == "__main__":
    main()
