import threading
import time
import unittest

from backend_admission_probe import Pool, await_state
from backend_process_probe import MAX_REQUEST, Outcome


def result(status="ok", spawned=True, reaped=True):
    return Outcome(status, b"ok" if status == "ok" else None,
                   spawned, reaped, 0 if reaped else None, 2, 0)


class AdmissionTests(unittest.TestCase):
    def setUp(self):
        self.pool = Pool(slots=1, pending=2, retained=10)
        self.threads = []
        self.releases = []
        self.rows = {}
        self.errors = []
        self.order = []

    def tearDown(self):
        for release in self.releases:
            release.set()
        for thread in self.threads:
            thread.join(5)
            self.assertFalse(thread.is_alive())
        self.assertEqual(self.errors, [])

    def begin(self, name, body=b"abc", outcome=None, seconds=5):
        release, cancel, entered = threading.Event(), threading.Event(), threading.Event()
        self.releases.append(release)

        def runner(data, deadline, token):
            self.order.append(name)
            entered.set()
            if not release.wait(4):
                raise AssertionError("test runner not released")
            return outcome if outcome is not None else result()

        def task():
            try:
                self.rows[name] = self.pool.run(body, time.monotonic() + seconds, cancel, runner)
            except Exception as exc:
                self.errors.append(type(exc).__name__)

        thread = threading.Thread(target=task, daemon=True)
        self.threads.append(thread)
        thread.start()
        return thread, release, cancel, entered

    def join(self, thread):
        thread.join(5)
        self.assertFalse(thread.is_alive())

    def refuse(self, body=b"x", seconds=5, cancel=None):
        def never(*args):
            self.fail("runner called for refused request")
        return self.pool.run(body, time.monotonic() + seconds,
                             cancel or threading.Event(), never)

    def test_fifo_overflow_and_release(self):
        a, ra, _, ea = self.begin("a")
        self.assertTrue(ea.wait(2))
        b, rb, _, eb = self.begin("b")
        await_state(self.pool, lambda s: s["pending"] == 1, 2)
        c, rc, _, ec = self.begin("c")
        await_state(self.pool, lambda s: s["pending"] == 2, 2)
        self.assertEqual(self.refuse().outcome.status, "queue_full")
        self.assertFalse(eb.is_set() or ec.is_set())
        ra.set()
        self.join(a)
        self.assertTrue(eb.wait(2))
        self.assertFalse(ec.is_set())
        rb.set()
        self.join(b)
        self.assertTrue(ec.wait(2))
        rc.set()
        self.join(c)
        self.assertEqual(self.order, ["a", "b", "c"])
        self.assertEqual(self.pool.snapshot()["retained_bytes"], 0)
        self.assertEqual(self.pool.snapshot()["peaks"], {
            "active": 1, "pending": 2, "retained_bytes": 9})

    def test_retained_limit_applies_to_active_and_queued(self):
        a, ra, _, ea = self.begin("a", b"123456")
        self.assertTrue(ea.wait(2))
        b, rb, _, eb = self.begin("b", b"1234")
        await_state(self.pool, lambda s: s["pending"] == 1, 2)
        self.assertEqual(self.refuse().outcome.status, "retained_limit")
        ra.set()
        self.join(a)
        self.assertTrue(eb.wait(2))
        self.assertEqual(self.pool.snapshot()["retained_bytes"], 4)
        rb.set()
        self.join(b)
        self.assertEqual(self.pool.snapshot()["retained_bytes"], 0)

    def test_queued_cancellation_and_expiry_never_run(self):
        a, ra, _, ea = self.begin("a")
        self.assertTrue(ea.wait(2))
        b, _, cb, eb = self.begin("b")
        await_state(self.pool, lambda s: s["pending"] == 1, 2)
        c, _, _, ec = self.begin("c", seconds=0.5)
        await_state(self.pool, lambda s: s["pending"] == 2, 2)
        cb.set()
        self.join(b)
        self.join(c)
        self.assertEqual(self.rows["b"].outcome.status, "cancelled")
        self.assertEqual(self.rows["c"].outcome.status, "deadline")
        self.assertFalse(eb.is_set() or ec.is_set())
        self.assertEqual(self.pool.snapshot()["retained_bytes"], 3)
        ra.set()
        self.join(a)

    def test_precondition_refusals(self):
        self.assertEqual(self.refuse(seconds=-1).outcome.status, "deadline")
        cancel = threading.Event()
        cancel.set()
        self.assertEqual(self.refuse(cancel=cancel).outcome.status, "cancelled")
        self.assertEqual(self.refuse(b"x" * (MAX_REQUEST + 1)).outcome.status, "input_limit")
        self.assertEqual(self.pool.snapshot()["peaks"]["active"], 0)

    def test_cleanup_failed_poison_retains_slot_and_drains_queue(self):
        a, ra, _, ea = self.begin("a", outcome=result("cleanup_failed", reaped=True))
        self.assertTrue(ea.wait(2))
        b, _, _, eb = self.begin("b")
        await_state(self.pool, lambda s: s["pending"] == 1, 2)
        ra.set()
        self.join(a)
        self.join(b)
        self.assertFalse(eb.is_set())
        self.assertEqual(self.rows["b"].outcome.status, "pool_poisoned")
        self.assertEqual(self.refuse().outcome.status, "pool_poisoned")
        state = self.pool.snapshot()
        self.assertTrue(state["poisoned"])
        self.assertEqual((state["active"], state["pending"], state["retained_bytes"]), (1, 0, 3))

    def test_unreaped_result_cannot_escape_success(self):
        admitted = self.pool.run(b"x", time.monotonic() + 1, threading.Event(),
                                 lambda *args: result(reaped=False))
        self.assertEqual(admitted.outcome.status, "cleanup_failed")
        self.assertIsNone(admitted.outcome.body)
        self.assertTrue(self.pool.snapshot()["poisoned"])

    def test_runner_exception_poison(self):
        def fail(*args):
            raise OSError("synthetic unknown cleanup")
        with self.assertRaises(OSError):
            self.pool.run(b"x", time.monotonic() + 1, threading.Event(), fail)
        self.assertTrue(self.pool.snapshot()["poisoned"])
        self.assertEqual(self.refuse().outcome.status, "pool_poisoned")

    def test_known_spawn_failure_releases_reservation(self):
        admitted = self.pool.run(b"x", time.monotonic() + 1, threading.Event(),
                                 lambda *args: result("spawn_failed", False, False))
        self.assertTrue(admitted.admitted)
        self.assertEqual(self.pool.snapshot()["active"], 0)
        self.assertFalse(self.pool.snapshot()["poisoned"])
        self.assertEqual(self.pool.run(b"x", time.monotonic() + 1, threading.Event(),
                                      lambda *args: result()).outcome.status, "ok")


if __name__ == "__main__":
    unittest.main()
