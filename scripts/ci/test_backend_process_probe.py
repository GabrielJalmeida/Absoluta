"""Real local subprocess tests for the synthetic supervisor."""
import pathlib
import sys
import threading
import time
import unittest
from unittest.mock import patch

from backend_process_probe import MAX_REQUEST, MAX_RESPONSE, supervise


def fixture(mode):
    # This is fixed test code, not an evaluator of user-supplied commands.
    if mode == "echo":
        sys.stdout.buffer.write(sys.stdin.buffer.read())
    elif mode == "empty":
        sys.stdin.buffer.read()
    elif mode == "overrun":
        sys.stdout.buffer.write(b"x" * (MAX_RESPONSE + 1))
        sys.stdout.buffer.flush()
        time.sleep(20)
    elif mode == "fail":
        sys.stdin.buffer.read()
        sys.stdout.buffer.write(b"partial")
        sys.stdout.buffer.flush()
        return 7
    elif mode == "hang":
        sys.stdout.buffer.write(b"started")
        sys.stdout.buffer.flush()
        time.sleep(20)
    else:
        return 3
    return 0


def command(mode):
    return (sys.executable, str(pathlib.Path(__file__).resolve()), "--fixture", mode)


class SupervisorTests(unittest.TestCase):
    def run_mode(self, mode, body=b"", seconds=5, **kwargs):
        return supervise(command(mode), body, time.monotonic() + seconds,
                         threading.Event(), **kwargs)

    def assert_outcome(self, result, status, body=None):
        self.assertEqual(result.status, status)
        self.assertEqual(result.body, body)
        self.assertTrue(result.spawned)
        self.assertTrue(result.reaped)
        self.assertIsNotNone(result.exit_code)

    def test_success_and_exact_response_limit(self):
        result = self.run_mode("echo", b"abcdefgh", response_limit=8)
        self.assert_outcome(result, "ok", b"abcdefgh")
        self.assertEqual(result.observed_bytes, 8)
        self.assertEqual(result.exit_code, 0)

    def test_exact_request_ceiling(self):
        body = b"x" * MAX_REQUEST
        result = self.run_mode("echo", body)
        self.assert_outcome(result, "ok", body)

    def test_request_over_limit_not_spawned(self):
        result = self.run_mode("echo", b"x" * (MAX_REQUEST + 1))
        self.assertEqual(result.status, "input_limit")
        self.assertFalse(result.spawned)
        self.assertIsNone(result.body)

    def test_output_limit_cannot_be_raised(self):
        result = self.run_mode("overrun", response_limit=MAX_RESPONSE * 2)
        self.assert_outcome(result, "output_limit")
        self.assertEqual(result.observed_bytes, MAX_RESPONSE + 1)

    def test_lowered_output_limit_and_no_partial_return(self):
        result = self.run_mode("overrun", response_limit=16)
        self.assert_outcome(result, "output_limit")
        self.assertEqual(result.observed_bytes, 17)

    def test_zero_response_limit(self):
        result = self.run_mode("empty", response_limit=0)
        self.assert_outcome(result, "ok", b"")
        result = self.run_mode("echo", b"x", response_limit=0)
        self.assert_outcome(result, "output_limit")
        self.assertEqual(result.observed_bytes, 1)

    def test_partial_failure_discards_bytes(self):
        result = self.run_mode("fail")
        self.assert_outcome(result, "worker_failed")
        self.assertEqual(result.observed_bytes, 7)

    def test_expired_before_spawn(self):
        result = supervise(command("echo"), b"42", time.monotonic() - 1,
                           threading.Event())
        self.assertEqual(result.status, "deadline")
        self.assertFalse(result.spawned)
        self.assertIsNone(result.body)

    def test_pre_cancelled_takes_precedence_over_deadline(self):
        signal = threading.Event()
        signal.set()
        result = supervise(command("echo"), b"42", time.monotonic() - 1, signal)
        self.assertEqual(result.status, "cancelled")
        self.assertFalse(result.spawned)

    def test_blocked_input_and_partial_output_on_deadline(self):
        result = self.run_mode("hang", b"x" * MAX_REQUEST, seconds=1)
        self.assert_outcome(result, "deadline")
        self.assertEqual(result.observed_bytes, 7)

    def test_cancel_after_marker_with_independent_neighbor_and_recovery(self):
        signal, emitted = threading.Event(), threading.Event()
        results = []

        def blocked():
            results.append(supervise(command("hang"), b"", time.monotonic() + 10,
                                     signal, first_output=emitted))

        thread = threading.Thread(target=blocked, daemon=True)
        thread.start()
        try:
            self.assertTrue(emitted.wait(5))
            self.assertTrue(thread.is_alive())
            self.assert_outcome(self.run_mode("echo", b"neighbor"), "ok", b"neighbor")
            self.assertTrue(thread.is_alive())
        finally:
            signal.set()
            thread.join(6)
        self.assertFalse(thread.is_alive())
        self.assertEqual(len(results), 1)
        self.assert_outcome(results[0], "cancelled")
        self.assertEqual(results[0].observed_bytes, 7)
        self.assert_outcome(self.run_mode("echo", b"recovery"), "ok", b"recovery")

    def test_spawn_failure_is_redacted(self):
        impossible = pathlib.Path(__file__).resolve() / "not_an_executable"
        result = supervise((str(impossible),), b"", time.monotonic() + 1, threading.Event())
        self.assertEqual(result.status, "spawn_failed")
        self.assertFalse(result.spawned)
        self.assertIsNone(result.body)

    def test_second_io_thread_setup_failure_reaps_child(self):
        original_start = threading.Thread.start
        calls = 0

        def start(worker):
            nonlocal calls
            calls += 1
            if calls == 2:
                raise RuntimeError("synthetic thread setup failure")
            return original_start(worker)

        with patch.object(threading.Thread, "start", start):
            result = self.run_mode("hang")
        self.assert_outcome(result, "supervisor_failed")

    def test_admission_failure_reaps_without_input(self):
        def reject(child):
            self.assertIsNone(child.poll())
            raise OSError("synthetic admission failure")
        result = self.run_mode("echo", b"secret", admission=reject)
        self.assert_outcome(result, "admission_failed")
        self.assertEqual(result.observed_bytes, None)

    def test_admission_success_before_input(self):
        calls = []
        def admit(child):
            calls.append(child.pid)
            self.assertIsNone(child.poll())
        result = self.run_mode("echo", b"ok", admission=admit)
        self.assert_outcome(result, "ok", b"ok")
        self.assertEqual(len(calls), 1)

    def test_admission_uses_original_deadline(self):
        def admit(_child):
            time.sleep(0.2)
        result = self.run_mode("echo", b"secret", seconds=0.1, admission=admit)
        self.assert_outcome(result, "deadline")
        self.assertIsNone(result.body)

    def test_monitor_error_fails_closed_and_reaps(self):
        def monitor(child):
            raise OSError("synthetic monitor failure")
        result = self.run_mode("hang", monitor=monitor)
        self.assert_outcome(result, "monitor_failed")

    def test_monitor_invalid_status_fails_closed(self):
        result = self.run_mode("hang", monitor=lambda child: "ok")
        self.assert_outcome(result, "monitor_failed")

    def test_invalid_trusted_options(self):
        for limit in (-1, True):
            with self.assertRaises(ValueError):
                self.run_mode("echo", response_limit=limit)
        with self.assertRaises(ValueError):
            supervise(command("echo"), b"", float("inf"), threading.Event())

    def test_no_input_data_in_failure_outcome(self):
        result = self.run_mode("fail", b"fixture secret")
        self.assert_outcome(result, "worker_failed")
        self.assertNotIn("fixture secret", repr(result))


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--fixture":
        raise SystemExit(fixture(sys.argv[2]))
    unittest.main()
