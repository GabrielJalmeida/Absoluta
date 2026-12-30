"""E4.4c bounded admission experiment; not a server or executor decision.

Only trusted fixture runners reach this ledger. Counts cover retained request
bytes and direct-child reservations, not transport, Python heap or OS memory.
"""
import argparse
import collections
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

from backend_process_probe import MAX_REQUEST, Outcome, summary, supervise
from backend_resource_probe import BOTH, MEMORY_BYTES, quota_for, verify_attached, finish_outcome

POLL = 0.01


@dataclasses.dataclass(frozen=True)
class Admission:
    outcome: Outcome
    admitted: bool
    wait_ns: int


class Pool:
    """FIFO admission with a bounded waiting queue and conservative cleanup.

    Caller threads are deliberately external to this probe (no server or
    thread-per-request architecture is endorsed). The runner must not return
    before cleanup. Any uncertain cleanup poisons this pool permanently.
    """

    def __init__(self, slots=2, pending=2, retained=128 * 1024):
        if any(type(n) is not int or n <= 0 for n in (slots, pending, retained)):
            raise ValueError("positive integer experiment limits required")
        self.slots, self.pending, self.retained = slots, pending, retained
        self.cv = threading.Condition()
        self.queue = collections.deque()
        self.active = 0
        self.bytes = 0
        self.poisoned = False
        self.peaks = {"active": 0, "pending": 0, "retained_bytes": 0}

    def snapshot(self):
        with self.cv:
            return {"active": self.active, "pending": len(self.queue),
                    "retained_bytes": self.bytes, "poisoned": self.poisoned,
                    "peaks": dict(self.peaks)}

    def record(self):
        for key, value in (("active", self.active), ("pending", len(self.queue)),
                           ("retained_bytes", self.bytes)):
            self.peaks[key] = max(self.peaks[key], value)
        self.cv.notify_all()

    def run(self, body, deadline, cancel, runner):
        entered = time.monotonic_ns()
        if not isinstance(body, bytes) or not math.isfinite(deadline):
            raise ValueError("invalid trusted configuration")
        size = len(body)

        def stopped():
            if self.poisoned:
                return "pool_poisoned"
            if cancel.is_set():
                return "cancelled"
            if time.monotonic() >= deadline:
                return "deadline"
            return None

        def refused(reason):
            elapsed = time.monotonic_ns() - entered
            return Admission(Outcome(reason, None, False, False, None, None,
                                     elapsed), False, elapsed)

        ticket = object()
        with self.cv:
            if (reason := stopped()) is not None:
                return refused(reason)
            if size > MAX_REQUEST:
                return refused("input_limit")
            if size > self.retained - self.bytes:
                return refused("retained_limit")
            if self.active < self.slots and not self.queue:
                self.active += 1
                self.bytes += size
                self.record()
            else:
                if len(self.queue) >= self.pending:
                    return refused("queue_full")
                self.queue.append(ticket)
                self.bytes += size
                self.record()
                while True:
                    if (reason := stopped()) is not None:
                        self.queue.remove(ticket)
                        self.bytes -= size
                        self.record()
                        return refused(reason)
                    if self.queue[0] is ticket and self.active < self.slots:
                        self.queue.popleft()
                        self.active += 1
                        self.record()
                        break
                    self.cv.wait(timeout=max(0.0, min(POLL, deadline - time.monotonic())))
        wait_ns = time.monotonic_ns() - entered
        clean = False
        try:
            # The trusted runner repeats deadline/cancel checks prior to spawn.
            result = runner(body, deadline, cancel)
            clean = result.status != "cleanup_failed" and (not result.spawned or result.reaped)
            if not clean:
                result = dataclasses.replace(result, status="cleanup_failed", body=None)
            return Admission(result, True, wait_ns)
        finally:
            with self.cv:
                if clean:
                    self.active -= 1
                    self.bytes -= size
                else:
                    # Keep reservation; never silently reuse an uncertain slot.
                    self.poisoned = True
                self.record()


def quota_runner(command, quota_rows, name, marker=None):
    """Only the caller's fixture configuration selects a fixed command."""
    def run(body, deadline, cancel):
        quota = quota_for(BOTH)
        try:
            outcome = supervise(command, body, deadline, cancel,
                                first_output=marker, admission=quota.attach, monitor=quota.monitor)
            outcome, quota_rows[name] = finish_outcome(quota, outcome)
            if outcome.spawned and outcome.status != "admission_failed":
                verify_attached(quota_rows[name], BOTH)
            return outcome
        finally:
            quota.close()
    return run


def await_state(pool, predicate, seconds=8):
    end = time.monotonic() + seconds
    with pool.cv:
        while not predicate(pool.snapshot()):
            remaining = end - time.monotonic()
            if remaining <= 0:
                raise AssertionError("admission state not reached")
            pool.cv.wait(remaining)


def real_probes(worker, invocation, report):
    pool = Pool()
    rows, quota_rows = report["scenarios"], report["quotas"]
    threads, cancellations, failures = [], [], []

    def record(name, result):
        rows[name] = {"admitted": result.admitted, "wait_ns": result.wait_ns,
                      **summary(result.outcome)}
        return result.outcome

    def start(name, binary, mode, body, seconds, marker=None):
        cancel = threading.Event()
        cancellations.append(cancel)
        deadline = time.monotonic() + seconds

        def task():
            try:
                result = pool.run(body, deadline, cancel,
                                  quota_runner((str(binary), mode), quota_rows, name, marker))
                if name == "queued_neighbor":
                    assert result.outcome.body == b"42"
                record(name, result)
            except Exception as exc:
                failures.append(type(exc).__name__)

        thread = threading.Thread(target=task, daemon=True)
        threads.append(thread)
        thread.start()
        return thread, cancel

    def join(thread):
        thread.join(10)
        assert not thread.is_alive(), "probe thread not joined"
        assert not failures, failures

    def immediate(name, body, seconds=5):
        return record(name, pool.run(body, time.monotonic() + seconds, threading.Event(),
                                    quota_runner((str(invocation), "invoke"), quota_rows, name)))

    def check(name, status, admitted, spawned, reaped):
        r = rows[name]
        assert (r["status"], r["admitted"], r["spawned"], r["reaped"]) == (
            status, admitted, spawned, reaped), r

    try:
        markers = [threading.Event(), threading.Event()]
        a, cancel_a = start("hold_a", worker, "hold", b"run", 25, markers[0])
        b, cancel_b = start("hold_b", worker, "hold", b"run", 25, markers[1])
        assert all(marker.wait(8) for marker in markers), "gated holds did not start"
        assert pool.snapshot()["active"] == 2

        # The expired and cancelled requests never enter the child lifecycle.
        q1, c1 = start("queued_cancel", invocation, "invoke", b"[6,7]", 20)
        await_state(pool, lambda s: s["pending"] == 1)
        q2, _ = start("queued_deadline", invocation, "invoke", b"[6,7]", 4)
        await_state(pool, lambda s: s["pending"] == 2)
        immediate("queue_full", b"[1,2]")
        check("queue_full", "queue_full", False, False, False)
        c1.set()
        join(q1)
        check("queued_cancel", "cancelled", False, False, False)
        join(q2)
        check("queued_deadline", "deadline", False, False, False)
        assert pool.snapshot()["active"] == 2 and a.is_alive() and b.is_alive()

        # FIFO promotes a real invocation after a cleaned slot. The other
        # real direct child remains alive throughout the neighbor's success.
        q3, _ = start("queued_neighbor", invocation, "invoke", b"[6,7]", 15)
        await_state(pool, lambda s: s["pending"] == 1)
        cancel_a.set()
        join(a)
        join(q3)
        check("hold_a", "cancelled", True, True, True)
        check("queued_neighbor", "ok", True, True, True)
        assert rows["queued_neighbor"]["observed_bytes"] == 2
        assert b.is_alive() and pool.snapshot()["active"] == 1
        cancel_b.set()
        join(b)
        check("hold_b", "cancelled", True, True, True)
        recovered = immediate("recovery", b"[4,4]")
        assert recovered.body == b"16"
        check("recovery", "ok", True, True, True)
        assert set(quota_rows) == {"hold_a", "hold_b", "queued_neighbor", "recovery"}
        for evidence in quota_rows.values():
            verify_attached(evidence, BOTH)
            if evidence["mechanism"] == "windows_job":
                assert evidence["accounting"]["active_processes"] == 0
        assert pool.snapshot() == {"active": 0, "pending": 0, "retained_bytes": 0,
                                  "poisoned": False, "peaks": {
                                      "active": 2, "pending": 2, "retained_bytes": 16}}
    finally:
        for cancel in cancellations:
            cancel.set()
        for thread in threads:
            thread.join(8)
        report["pool"] = pool.snapshot()
        report["all_threads_joined"] = all(not thread.is_alive() for thread in threads)
        assert report["all_threads_joined"]


def main():
    parser = argparse.ArgumentParser()
    suffix = ".exe" if os.name == "nt" else ""
    parser.add_argument("--worker", type=pathlib.Path, default=pathlib.Path(
        "target/release/examples/backend_resource_worker" + suffix))
    parser.add_argument("--invocation-worker", type=pathlib.Path, default=pathlib.Path(
        "target/release/examples/backend_process_worker" + suffix))
    parser.add_argument("--output", type=pathlib.Path, required=True)
    args = parser.parse_args()
    worker, invocation = (path.resolve(strict=True) for path in (args.worker, args.invocation_worker))
    args.output.parent.mkdir(parents=True, exist_ok=True)

    def digest(path):
        return hashlib.sha256(path.read_bytes()).hexdigest()

    report = {
        "protocol": "E4.4c-v1", "git_sha": subprocess.check_output(
            ("git", "rev-parse", "HEAD"), text=True).strip(),
        "platform": platform.platform(), "runner_os": os.environ.get("RUNNER_OS"),
        "worker_sha256": digest(worker), "invocation_worker_sha256": digest(invocation),
        "source_sha256": {name: digest(pathlib.Path(__file__).with_name(name)) for name in (
            "backend_admission_probe.py", "backend_process_probe.py", "backend_resource_probe.py")},
        "policy": {"active_slots": 2, "pending_slots": 2, "retained_request_bytes": 128 * 1024,
                   "per_child_limit_bytes": MEMORY_BYTES, "request_cap_bytes": MAX_REQUEST},
        "complete": False, "scenarios": {}, "quotas": {},
        "note": "external trusted caller threads; not global RSS or transport admission",
    }
    try:
        real_probes(worker, invocation, report)
        report["complete"] = True
    finally:
        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        print(json.dumps(report, separators=(",", ":")))


if __name__ == "__main__":
    main()
