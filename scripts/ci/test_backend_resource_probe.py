"""Test the actual host quota adapter with only bounded synthetic children."""
import pathlib
import sys
import time
import unittest

from backend_process_probe import CLEANUP
from backend_resource_probe import (
    BOTH, CPU, MEMORY, LARGE_BYTES, SMALL_BYTES, CPU_USER_TICKS, WATCHDOG_EXIT_CODE,
    WindowsQuota, execute, finish_outcome, quota_for,
    verify_attached, verify_cpu_exit, verify_success,
)


def fixture(mode):
    # Gate is prerequisite; no resource workload happens before it.
    if sys.stdin.buffer.read(4) != b"run":
        return 2
    if mode in ("small", "large"):
        try:
            data = bytearray(SMALL_BYTES if mode == "small" else LARGE_BYTES)
            for index in range(0, len(data), 4096):
                data[index] = 1
            result = b"allocated"
        except MemoryError:
            result = b"denied"
    elif mode == "cpu":
        # A five-second wall interval need not consume even one CPU second
        # on a busy CI runner. Target process CPU time, with a separate
        # finite wall guard. Guard exit is not proof of quota enforcement.
        cpu_until = time.process_time() + 3
        wall_until = time.monotonic() + 12
        n = 0
        while time.process_time() < cpu_until:
            if time.monotonic() >= wall_until:
                return 4
            for _ in range(4096):
                n = (n * 1_664_525 + 1_013_904_223) & 0xFFFFFFFF
        result = b"complete"
    else:
        return 3
    sys.stdout.buffer.write(result)
    sys.stdout.buffer.flush()
    return 0


def command(mode):
    return (sys.executable, str(pathlib.Path(__file__).resolve()), "--fixture", mode)


class ResourceTests(unittest.TestCase):
    def test_control_and_memory_enforcement(self):
        baseline, _ = execute(command("large"), b"run")
        verify_success(baseline, b"allocated")
        below, evidence = execute(command("small"), b"run", MEMORY)
        verify_attached(evidence, MEMORY)
        verify_success(below, b"allocated")
        above, evidence = execute(command("large"), b"run", MEMORY)
        verify_attached(evidence, MEMORY)
        verify_success(above, b"denied")

    def test_cpu_enforcement_and_recovery(self):
        result, evidence = execute(command("cpu"), b"run", CPU)
        verify_attached(evidence, CPU)
        verify_cpu_exit(result, evidence)
        recovery, evidence = execute(command("small"), b"run", BOTH)
        verify_attached(evidence, BOTH)
        verify_success(recovery, b"allocated")

    def test_cpu_verifier_rejects_clean_exit_and_ambiguous_failure(self):
        from backend_process_probe import Outcome

        evidence = {"mechanism": "windows_job", "accounting": {
            "terminated_due_to_limit": 0, "user_cpu_100ns": 11_000_000, "active_processes": 0}}
        with self.assertRaises(AssertionError):
            verify_cpu_exit(Outcome("ok", b"complete", True, True, 0, 8, 0), evidence)
        with self.assertRaises(AssertionError):
            verify_cpu_exit(Outcome("worker_failed", None, True, True, 4, 0, 0), evidence)
        with self.assertRaises(AssertionError):
            verify_cpu_exit(Outcome("deadline", None, True, True, 1, 0, 0), evidence)

    def test_watchdog_distinguishes_measured_termination_from_noncompliance(self):
        from backend_process_probe import Outcome
        from types import SimpleNamespace
        from unittest.mock import Mock

        q = WindowsQuota.__new__(WindowsQuota)
        q.limits, q.attached, q.job = CPU, True, object()
        q.watchdog = {"enabled": True, "sample_user_cpu_100ns": None,
                      "termination_requested": False}
        q.kernel = SimpleNamespace(TerminateJobObject=Mock(return_value=True))
        q.Accounting = object
        accounting = SimpleNamespace(TotalProcesses=1, ActiveProcesses=1,
                                     TotalUserTime=CPU_USER_TICKS - 1)
        q.query = Mock(return_value=accounting)
        child = SimpleNamespace(wait=Mock(return_value=WATCHDOG_EXIT_CODE))
        self.assertIsNone(q.monitor(child))
        q.kernel.TerminateJobObject.assert_not_called()
        accounting.TotalUserTime = CPU_USER_TICKS + 100
        self.assertEqual(q.monitor(child), "cpu_limit")
        q.kernel.TerminateJobObject.assert_called_once_with(q.job, WATCHDOG_EXIT_CODE)
        child.wait.assert_called_once_with(timeout=1)
        evidence = {"mechanism": "windows_job", "watchdog": dict(q.watchdog),
                    "accounting": {"total_processes": 1, "terminated_due_to_limit": 0,
                                   "active_processes": 0, "user_cpu_100ns": CPU_USER_TICKS + 200}}
        limited = Outcome("cpu_limit", None, True, True, WATCHDOG_EXIT_CODE, 0, 0)
        verify_cpu_exit(limited, evidence)
        evidence["accounting"]["user_cpu_100ns"] = 50_000_000
        with self.assertRaises(AssertionError):
            verify_cpu_exit(limited, evidence)
        q.evidence = Mock(return_value=evidence)
        result, _ = finish_outcome(q, Outcome("ok", b"complete", True, True, 0, 8, 0))
        self.assertEqual(result.status, "cpu_uncontained")
        self.assertIsNone(result.body)

    def test_final_job_accounting_waits_for_zero_before_publishing(self):
        from backend_process_probe import Outcome
        from types import SimpleNamespace
        from unittest.mock import Mock, patch

        initial = {"mechanism": "windows_job", "accounting": {
            "total_processes": 1, "active_processes": 1, "user_cpu_100ns": 0}}
        settled = {"mechanism": "windows_job", "accounting": {
            "total_processes": 1, "active_processes": 0, "user_cpu_100ns": 10}}
        quota = SimpleNamespace(limits=BOTH, attached=True,
                                evidence=Mock(side_effect=[initial, settled]))
        original = Outcome("ok", b"42", True, True, 0, 2, 0)
        with patch("backend_resource_probe.time.sleep") as sleep:
            result, evidence = finish_outcome(quota, original)
        self.assertEqual(result, original)
        self.assertEqual(evidence, settled)
        self.assertEqual(quota.evidence.call_count, 2)
        sleep.assert_called_once()

    def test_final_job_accounting_preserves_publication_deadline_and_cancel(self):
        from backend_process_probe import Outcome
        from types import SimpleNamespace
        from unittest.mock import Mock, patch
        import threading

        initial = {"mechanism": "windows_job", "accounting": {
            "total_processes": 1, "active_processes": 1, "user_cpu_100ns": 0}}
        settled = {"mechanism": "windows_job", "accounting": {
            "total_processes": 1, "active_processes": 0, "user_cpu_100ns": 10}}
        original = Outcome("ok", b"42", True, True, 0, 2, 0)
        for cancelled, expected in [(False, "deadline"), (True, "cancelled")]:
            with self.subTest(expected=expected):
                token = threading.Event()
                quota = SimpleNamespace(limits=BOTH, attached=True,
                                        evidence=Mock(side_effect=[initial, settled]))

                def settle(delay):
                    if cancelled:
                        token.set()

                with patch("backend_resource_probe.time.monotonic",
                           side_effect=[0.0, 0.0, 1.0]), patch(
                               "backend_resource_probe.time.sleep", side_effect=settle):
                    result, evidence = finish_outcome(
                        quota, original, deadline=0.5, cancel=token)
                self.assertEqual(result.status, expected)
                self.assertIsNone(result.body)
                self.assertEqual(evidence, settled)

    def test_final_job_accounting_timeout_refuses_bytes(self):
        from backend_process_probe import Outcome
        from types import SimpleNamespace
        from unittest.mock import Mock, patch

        active = {"mechanism": "windows_job", "accounting": {
            "total_processes": 1, "active_processes": 1, "user_cpu_100ns": 0}}
        quota = SimpleNamespace(limits=BOTH, attached=True, evidence=Mock(return_value=active))
        original = Outcome("ok", b"42", True, True, 0, 2, 0)
        with patch("backend_resource_probe.time.monotonic",
                   side_effect=[0.0, 0.0, CLEANUP]), patch("backend_resource_probe.time.sleep"):
            result, evidence = finish_outcome(quota, original)
        self.assertEqual(result.status, "cleanup_failed")
        self.assertTrue(result.reaped)
        self.assertIsNone(result.body)
        self.assertEqual(evidence["accounting"]["active_processes"], 1)
        self.assertEqual(quota.evidence.call_count, 2)

    def test_final_job_accounting_rejects_unexpected_members_or_unreaped_child(self):
        from backend_process_probe import Outcome
        from types import SimpleNamespace
        from unittest.mock import Mock, patch

        for total, active, reaped in [(2, 0, True), (1, 2, True), (1, 0, False)]:
            with self.subTest(total=total, active=active, reaped=reaped):
                snapshot = {"mechanism": "windows_job", "accounting": {
                    "total_processes": total, "active_processes": active, "user_cpu_100ns": 0}}
                quota = SimpleNamespace(limits=BOTH, attached=True,
                                        evidence=Mock(return_value=snapshot))
                original = Outcome("ok", b"42", True, reaped, 0, 2, 0)
                with patch("backend_resource_probe.time.sleep") as sleep:
                    result, evidence = finish_outcome(quota, original)
                self.assertEqual(result.status, "cleanup_failed")
                self.assertIsNone(result.body)
                self.assertEqual(evidence, snapshot)
                sleep.assert_not_called()

    def test_watchdog_termination_failure_is_not_attributed_to_quota(self):
        from types import SimpleNamespace
        from unittest.mock import Mock

        q = WindowsQuota.__new__(WindowsQuota)
        q.limits, q.attached, q.job = CPU, True, object()
        q.watchdog = {"enabled": True, "sample_user_cpu_100ns": None,
                      "termination_requested": False}
        q.kernel = SimpleNamespace(TerminateJobObject=Mock(return_value=False))
        q.Accounting = object
        q.query = Mock(return_value=SimpleNamespace(TotalProcesses=1, ActiveProcesses=1,
                                                    TotalUserTime=CPU_USER_TICKS))
        child = SimpleNamespace(wait=Mock())
        with self.assertRaises(OSError):
            q.monitor(child)
        self.assertFalse(q.watchdog["termination_requested"])
        child.wait.assert_not_called()

    def test_no_gate_no_resource_work(self):
        result, evidence = execute(command("large"), b"bad", MEMORY)
        verify_attached(evidence, MEMORY)
        self.assertEqual(result.status, "worker_failed")
        self.assertEqual(result.exit_code, 2)
        self.assertTrue(result.reaped)
        self.assertEqual(result.observed_bytes, 0)
        self.assertIsNone(result.body)

    def test_unsupported_os_does_not_fallback(self):
        from unittest.mock import patch
        with patch("backend_resource_probe.sys.platform", "unsupported"):
            with self.assertRaises(OSError):
                quota_for(BOTH)

    @unittest.skipUnless(sys.platform.startswith("linux"), "Linux prlimit only")
    def test_inherited_stricter_limits_fail_closed(self):
        import resource
        from backend_process_probe import supervise
        import threading

        quota = quota_for(MEMORY)
        def stricter_before_attach(child):
            # Same owned child; simulate a lower inherited ceiling.
            resource.prlimit(child.pid, resource.RLIMIT_AS, (64 * 1024 * 1024,) * 2)
            quota.attach(child)

        result = supervise(command("large"), b"run", time.monotonic() + 5,
                           threading.Event(), admission=stricter_before_attach)
        self.assertEqual(result.status, "admission_failed")
        self.assertTrue(result.reaped)
        self.assertIsNone(result.body)
        self.assertFalse(quota.evidence()["attached"])


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--fixture":
        raise SystemExit(fixture(sys.argv[2]))
    unittest.main()
