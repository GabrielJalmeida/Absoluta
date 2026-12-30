"""Fixed synthetic tenant isolation tests; no real credentials or data."""
import threading
import time
import unittest

from backend_admission_probe import Pool, TenantLimits, await_state
from backend_process_probe import Outcome


def ok():
    return Outcome("ok", b"ok", True, True, 0, 2, 0)


class TenantAdmissionTests(unittest.TestCase):
    def setUp(self):
        self.pool = Pool(slots=2, pending=2, retained=20,
                         tenant_limits=TenantLimits(("a", "b", "c"), 1, 1, 10))
        self.threads, self.releases, self.errors = [], [], []
        self.rows, self.order = {}, []

    def tearDown(self):
        for release in self.releases:
            release.set()
        for thread in self.threads:
            thread.join(5)
            self.assertFalse(thread.is_alive())
        self.assertEqual(self.errors, [])

    def begin(self, name, tenant, body=b"abc", *, seconds=5, outcome=None):
        release, cancel, entered = threading.Event(), threading.Event(), threading.Event()
        self.releases.append(release)

        def runner(*args):
            self.order.append(name)
            entered.set()
            if not release.wait(4):
                raise AssertionError("runner not released")
            return ok() if outcome is None else outcome

        def task():
            try:
                self.rows[name] = self.pool.run(body, time.monotonic() + seconds, cancel,
                                                runner, tenant=tenant)
            except Exception as exc:
                self.errors.append(type(exc).__name__)

        thread = threading.Thread(target=task, daemon=True)
        self.threads.append(thread)
        thread.start()
        return thread, release, cancel, entered

    def join(self, thread):
        thread.join(5)
        self.assertFalse(thread.is_alive())

    def refusal(self, tenant, body=b"x"):
        def never(*args):
            self.fail("refused request invoked runner")
        r = self.pool.run(body, time.monotonic() + 5, threading.Event(), never, tenant=tenant)
        self.assertFalse(r.admitted)
        self.assertFalse(r.outcome.spawned)
        return r.outcome.status

    def test_saturated_tenant_does_not_block_neighbor(self):
        a, ra, _, ea = self.begin("a", "a")
        self.assertTrue(ea.wait(2))
        qa, rqa, _, eqa = self.begin("qa", "a")
        await_state(self.pool, lambda s: s["pending"] == 1, 2)
        self.assertFalse(eqa.is_set())
        self.assertEqual(self.refusal("a"), "tenant_queue_full")
        b, rb, _, eb = self.begin("b", "b")
        self.assertTrue(eb.wait(2))
        self.assertEqual(self.order, ["a", "b"])
        self.assertFalse(eqa.is_set())
        c, rc, _, ec = self.begin("c", "c")
        await_state(self.pool, lambda s: s["pending"] == 2, 2)
        rb.set()
        self.join(b)
        self.assertTrue(ec.wait(2))
        self.assertFalse(eqa.is_set())
        rc.set()
        self.join(c)
        ra.set()
        self.join(a)
        self.assertTrue(eqa.wait(2))
        rqa.set()
        self.join(qa)
        self.assertEqual(self.order, ["a", "b", "c", "qa"])
        state = self.pool.snapshot()
        self.assertEqual((state["active"], state["pending"], state["retained_bytes"]), (0, 0, 0))
        self.assertEqual(state["peaks"]["active"], 2)
        self.assertEqual(state["tenants"]["a"]["peaks"]["active"], 1)

    def test_per_tenant_bytes_and_recovery(self):
        a, ra, _, ea = self.begin("a", "a", body=b"123456")
        self.assertTrue(ea.wait(2))
        self.assertEqual(self.refusal("a", b"12345"), "tenant_retained_limit")
        b, rb, _, eb = self.begin("b", "b", body=b"123456")
        self.assertTrue(eb.wait(2))
        q, _, cq, eq = self.begin("qa", "a", body=b"1234")
        await_state(self.pool, lambda s: s["pending"] == 1, 2)
        self.assertEqual(self.refusal("a"), "tenant_retained_limit")
        cq.set()
        self.join(q)
        self.assertFalse(eq.is_set())
        self.assertEqual(self.pool.snapshot()["tenants"]["a"]["retained_bytes"], 6)
        ra.set()
        rb.set()
        self.join(a)
        self.join(b)
        rec = self.pool.run(b"1234567890", time.monotonic() + 1, threading.Event(),
                            lambda *args: ok(), tenant="a")
        self.assertEqual(rec.outcome.status, "ok")

    def test_unknown_principal_does_not_allocate_tracking(self):
        for tenant in (None, "unknown", [], "a" * 100):
            self.assertEqual(self.refusal(tenant), "unknown_tenant")
        state = self.pool.snapshot()
        self.assertEqual(set(state["tenants"]), {"a", "b", "c"})
        self.assertEqual(state["peaks"], {"active": 0, "pending": 0, "retained_bytes": 0})

    def test_queued_deadline_releases_only_own_reservation(self):
        a, ra, _, ea = self.begin("a", "a")
        self.assertTrue(ea.wait(2))
        q, _, _, eq = self.begin("q", "a", seconds=0.5)
        await_state(self.pool, lambda s: s["pending"] == 1, 2)
        self.join(q)
        self.assertFalse(eq.is_set())
        self.assertEqual(self.rows["q"].outcome.status, "deadline")
        self.assertEqual(self.pool.snapshot()["tenants"]["a"]["retained_bytes"], 3)
        ra.set()
        self.join(a)

    def test_uncertain_cleanup_retains_tenant_reservation_and_blocks_all(self):
        bad = Outcome("cleanup_failed", None, True, False, None, None, 0)
        a, ra, _, ea = self.begin("a", "a", outcome=bad)
        self.assertTrue(ea.wait(2))
        q, _, _, eq = self.begin("q", "a")
        await_state(self.pool, lambda s: s["pending"] == 1, 2)
        ra.set()
        self.join(a)
        self.join(q)
        self.assertFalse(eq.is_set())
        self.assertEqual(self.rows["q"].outcome.status, "pool_poisoned")
        self.assertEqual(self.refusal("b"), "pool_poisoned")
        state = self.pool.snapshot()
        self.assertTrue(state["poisoned"])
        self.assertEqual(state["tenants"]["a"]["active"], 1)
        self.assertEqual(state["tenants"]["a"]["retained_bytes"], 3)
        self.assertEqual(state["tenants"]["b"]["active"], 0)

    def test_policy_must_be_bounded_and_immutable(self):
        for args in [(("a", "a"), 1, 1, 1), ((), 1, 1, 1),
                     (("a",), 0, 1, 1), (["a"], 1, 1, 1)]:
            with self.assertRaises(ValueError):
                TenantLimits(*args)
        with self.assertRaises(ValueError):
            Pool(slots=2, tenant_limits=TenantLimits(("a",), 3, 1, 1))


if __name__ == "__main__":
    unittest.main()
