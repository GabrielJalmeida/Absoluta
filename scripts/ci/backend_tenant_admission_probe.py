"""E4.4d: experimental tenant admission isolation with fixed synthetic IDs."""
import argparse
import hashlib
import json
import os
import pathlib
import platform
import subprocess
import threading
import time

from backend_admission_probe import Pool, TenantLimits, await_state, quota_runner
from backend_process_probe import MAX_REQUEST, summary
from backend_resource_probe import BOTH, MEMORY_BYTES, verify_attached

POLICY = TenantLimits(("a", "b", "c"), 1, 1, MAX_REQUEST)


def real_probes(worker, invocation, report):
    pool = Pool(tenant_limits=POLICY)
    rows, quotas = report["scenarios"], report["quotas"]
    threads, cancellations, failures = [], [], []

    def record(name, result, expected=None):
        rows[name] = {"admitted": result.admitted, "wait_ns": result.wait_ns,
                      **summary(result.outcome)}
        if expected is not None:
            assert result.outcome.body == expected, "fixture invocation result mismatch"
        return result.outcome

    def start(name, tenant, binary, mode, body, marker=None, expected=None):
        cancel = threading.Event()
        cancellations.append(cancel)
        deadline = time.monotonic() + 25

        def task():
            try:
                result = pool.run(body, deadline, cancel, quota_runner(
                    (str(binary), mode), quotas, name, marker), tenant=tenant)
                record(name, result, expected)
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

    def immediate(name, tenant, body, expected=None):
        result = pool.run(body, time.monotonic() + 5, threading.Event(), quota_runner(
            (str(invocation), "invoke"), quotas, name), tenant=tenant)
        return record(name, result, expected)

    def require(name, status, admitted):
        row = rows[name]
        assert (row["status"], row["admitted"], row["spawned"], row["reaped"]) == (
            status, admitted, admitted, admitted), row

    try:
        a_marker, b_marker = threading.Event(), threading.Event()
        a, cancel_a = start("hold_a", "a", worker, "hold", b"run", a_marker)
        assert a_marker.wait(8), "first gate did not reach its marker"
        qa, _ = start("queued_a", "a", invocation, "invoke", b"[4,4]", expected=b"16")
        await_state(pool, lambda s: s["tenants"]["a"]["pending"] == 1)
        # One active, one queued for A, despite spare global execution space.
        assert pool.snapshot()["active"] == 1 and qa.is_alive()
        immediate("tenant_queue_full", "a", b"[1,2]")
        require("tenant_queue_full", "tenant_queue_full", False)
        immediate("tenant_retained_limit", "a", b"x" * MAX_REQUEST)
        require("tenant_retained_limit", "tenant_retained_limit", False)
        immediate("unknown_tenant", "unknown", b"[1,2]")
        require("unknown_tenant", "unknown_tenant", False)
        assert set(pool.snapshot()["tenants"]) == {"a", "b", "c"}

        # Eligible B can start despite the earlier A ticket blocked by A's cap.
        b, cancel_b = start("hold_b", "b", worker, "hold", b"run", b_marker)
        assert b_marker.wait(8), "eligible neighbor did not start"
        assert pool.snapshot()["active"] == 2 and qa.is_alive()
        qc, _ = start("queued_c", "c", invocation, "invoke", b"[6,7]", expected=b"42")
        await_state(pool, lambda s: s["pending"] == 2)
        report["saturation_state"] = pool.snapshot()
        cancel_b.set()
        join(b)
        require("hold_b", "cancelled", True)
        join(qc)
        require("queued_c", "ok", True)
        # C completed even though A's older ticket remained ineligible and
        # A's direct child was still active. No additional A child started.
        state = pool.snapshot()
        assert a.is_alive() and qa.is_alive() and "queued_a" not in quotas
        assert state["tenants"]["a"]["active"] == 1
        assert state["tenants"]["a"]["pending"] == 1
        assert state["active"] == 1 and state["pending"] == 1
        report["neighbor_state"] = state

        cancel_a.set()
        join(a)
        require("hold_a", "cancelled", True)
        join(qa)
        require("queued_a", "ok", True)
        immediate("recovery_b", "b", b"[3,5]", expected=b"15")
        require("recovery_b", "ok", True)
        assert set(quotas) == {"hold_a", "hold_b", "queued_a", "queued_c", "recovery_b"}
        for evidence in quotas.values():
            verify_attached(evidence, BOTH)
            if evidence["mechanism"] == "windows_job":
                assert evidence["accounting"]["active_processes"] == 0
        state = pool.snapshot()
        assert (state["active"], state["pending"], state["retained_bytes"], state["poisoned"]) == (
            0, 0, 0, False)
        assert state["peaks"] == {"active": 2, "pending": 2, "retained_bytes": 16}
        for counts in state["tenants"].values():
            assert (counts["active"], counts["pending"], counts["retained_bytes"]) == (0, 0, 0)
            assert counts["peaks"]["active"] == 1 and counts["peaks"]["pending"] <= 1
            assert counts["peaks"]["retained_bytes"] <= MAX_REQUEST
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
        "protocol": "E4.4d-v1", "git_sha": subprocess.check_output(
            ("git", "rev-parse", "HEAD"), text=True).strip(),
        "platform": platform.platform(), "runner_os": os.environ.get("RUNNER_OS"),
        "worker_sha256": digest(worker), "invocation_worker_sha256": digest(invocation),
        "source_sha256": {name: digest(pathlib.Path(__file__).with_name(name)) for name in (
            "backend_tenant_admission_probe.py", "backend_admission_probe.py",
            "backend_process_probe.py", "backend_resource_probe.py")},
        "policy": {"global_active": 2, "global_pending": 2,
                   "global_retained_request_bytes": 128 * 1024,
                   "synthetic_principals": len(POLICY.principals),
                   "tenant_active": POLICY.active, "tenant_pending": POLICY.pending,
                   "tenant_retained_request_bytes": POLICY.retained,
                   "request_cap_bytes": MAX_REQUEST, "per_child_limit_bytes": MEMORY_BYTES},
        "complete": False, "scenarios": {}, "quotas": {},
        "note": "fixed trusted synthetic identities; admission isolation, not auth or data isolation",
    }
    try:
        real_probes(worker, invocation, report)
        report["complete"] = True
    finally:
        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        print(json.dumps(report, separators=(",", ":")))


if __name__ == "__main__":
    main()
