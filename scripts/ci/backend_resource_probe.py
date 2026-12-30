"""E4.4b: operator-owned resource quota experiment, never a sandbox.

The child must wait for bounded input before fixture work. The supervisor
applies OS controls before releasing that gate; startup is not suspended.
"""
import argparse
import dataclasses
import hashlib
import json
import os
import pathlib
import platform
import signal
import subprocess
import sys
import threading
import time

from backend_process_probe import CLEANUP, POLL, supervise, summary

MEMORY_BYTES = 96 * 1024 * 1024
CPU_SOFT_SECONDS = 1
CPU_HARD_SECONDS = 2
CPU_USER_TICKS = 10_000_000
CPU_EVIDENCE_MAX_TICKS = 20_000_000
WATCHDOG_EXIT_CODE = 97
SMALL_BYTES = 8 * 1024 * 1024
LARGE_BYTES = 128 * 1024 * 1024


@dataclasses.dataclass(frozen=True)
class Limits:
    memory: bool
    cpu: bool


MEMORY = Limits(memory=True, cpu=False)
CPU = Limits(memory=False, cpu=True)
BOTH = Limits(memory=True, cpu=True)


class LinuxQuota:
    """Only lower the limits of the direct, trusted, gated child."""
    def __init__(self, limits):
        import resource
        self.resource = resource
        self.limits = limits
        self.attached = False
        self.readback = {}
        self.failure = None

    def attach(self, child):
        r = self.resource
        entries = []
        if self.limits.memory:
            entries.append(("address_space", r.RLIMIT_AS, (MEMORY_BYTES, MEMORY_BYTES)))
        if self.limits.cpu:
            # SIGXCPU may have a core-dump default action; do not create one.
            entries.append(("core_bytes", r.RLIMIT_CORE, (0, 0)))
            entries.append(("cpu_seconds", r.RLIMIT_CPU, (CPU_SOFT_SECONDS, CPU_HARD_SECONDS)))
        try:
            for name, kind, requested in entries:
                prior = r.prlimit(child.pid, kind)
                # Never raise an inherited soft or hard limit. A stricter
                # environment is explicit failure, not a weaker fallback.
                if any(old != r.RLIM_INFINITY and old < new
                       for old, new in zip(prior, requested)):
                    raise OSError("inherited limit below fixed experiment")
                r.prlimit(child.pid, kind, requested)
                observed = r.prlimit(child.pid, kind)
                if observed != requested:
                    raise OSError("resource limit readback mismatch")
                self.readback[name] = list(observed)
            self.attached = True
        except (OSError, ValueError) as exc:
            self.failure = {"stage": "prlimit", "errno": getattr(exc, "errno", None)}
            raise

    def evidence(self):
        return {"mechanism": "linux_prlimit", "attached": self.attached,
                "readback": self.readback, "failure": self.failure}

    def monitor(self, child):
        return None

    def close(self):
        pass


class WindowsQuota:
    """One unnamed Job Object per gated child; no breakaway or fallback."""
    # winnt.h flag values, JobObject*Information classes.
    PROCESS_TIME = 0x00000002
    PROCESS_MEMORY = 0x00000100
    KILL_ON_CLOSE = 0x00002000
    BASIC_ACCOUNTING = 1
    EXTENDED_LIMIT = 9

    def __init__(self, limits):
        import ctypes
        from ctypes import wintypes

        if ctypes.sizeof(ctypes.c_void_p) != 8:
            raise OSError("resource probe supports Windows x64 only")

        class BasicLimits(ctypes.Structure):
            _fields_ = [
                ("PerProcessUserTimeLimit", ctypes.c_int64),
                ("PerJobUserTimeLimit", ctypes.c_int64),
                ("LimitFlags", wintypes.DWORD),
                ("MinimumWorkingSetSize", ctypes.c_size_t),
                ("MaximumWorkingSetSize", ctypes.c_size_t),
                ("ActiveProcessLimit", wintypes.DWORD),
                ("Affinity", ctypes.c_size_t),
                ("PriorityClass", wintypes.DWORD),
                ("SchedulingClass", wintypes.DWORD),
            ]

        class IoCounters(ctypes.Structure):
            _fields_ = [(name, ctypes.c_uint64) for name in (
                "ReadOperationCount", "WriteOperationCount", "OtherOperationCount",
                "ReadTransferCount", "WriteTransferCount", "OtherTransferCount",
            )]

        class ExtendedLimits(ctypes.Structure):
            _fields_ = [
                ("BasicLimitInformation", BasicLimits),
                ("IoInfo", IoCounters),
                ("ProcessMemoryLimit", ctypes.c_size_t),
                ("JobMemoryLimit", ctypes.c_size_t),
                ("PeakProcessMemoryUsed", ctypes.c_size_t),
                ("PeakJobMemoryUsed", ctypes.c_size_t),
            ]

        class Accounting(ctypes.Structure):
            _fields_ = [
                ("TotalUserTime", ctypes.c_int64),
                ("TotalKernelTime", ctypes.c_int64),
                ("ThisPeriodTotalUserTime", ctypes.c_int64),
                ("ThisPeriodTotalKernelTime", ctypes.c_int64),
                ("TotalPageFaultCount", wintypes.DWORD),
                ("TotalProcesses", wintypes.DWORD),
                ("ActiveProcesses", wintypes.DWORD),
                ("TotalTerminatedProcesses", wintypes.DWORD),
            ]

        if (ctypes.sizeof(BasicLimits), ctypes.sizeof(ExtendedLimits),
                ctypes.sizeof(Accounting)) != (64, 144, 48):
            raise OSError("unexpected Win32 x64 structure layout")

        k = ctypes.WinDLL("kernel32", use_last_error=True)
        k.CreateJobObjectW.argtypes = [wintypes.LPVOID, wintypes.LPCWSTR]
        k.CreateJobObjectW.restype = wintypes.HANDLE
        k.SetInformationJobObject.argtypes = [
            wintypes.HANDLE, ctypes.c_int, wintypes.LPVOID, wintypes.DWORD,
        ]
        k.SetInformationJobObject.restype = wintypes.BOOL
        k.QueryInformationJobObject.argtypes = [
            wintypes.HANDLE, ctypes.c_int, wintypes.LPVOID, wintypes.DWORD,
            ctypes.POINTER(wintypes.DWORD),
        ]
        k.QueryInformationJobObject.restype = wintypes.BOOL
        k.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
        k.OpenProcess.restype = wintypes.HANDLE
        k.AssignProcessToJobObject.argtypes = [wintypes.HANDLE, wintypes.HANDLE]
        k.AssignProcessToJobObject.restype = wintypes.BOOL
        k.TerminateJobObject.argtypes = [wintypes.HANDLE, wintypes.UINT]
        k.TerminateJobObject.restype = wintypes.BOOL
        k.CloseHandle.argtypes = [wintypes.HANDLE]
        k.CloseHandle.restype = wintypes.BOOL
        self.ctypes = ctypes
        self.kernel = k
        self.ExtendedLimits = ExtendedLimits
        self.Accounting = Accounting
        self.limits = limits
        self.attached = False
        self.failure = None
        self.readback = {}
        self.watchdog = {"enabled": limits.cpu, "sample_user_cpu_100ns": None,
                         "termination_requested": False}
        self.job = k.CreateJobObjectW(None, None)
        if not self.job:
            raise OSError("CreateJobObjectW failed")
        try:
            config = ExtendedLimits()
            flags = self.KILL_ON_CLOSE
            if limits.memory:
                flags |= self.PROCESS_MEMORY
                config.ProcessMemoryLimit = MEMORY_BYTES
            if limits.cpu:
                flags |= self.PROCESS_TIME
                config.BasicLimitInformation.PerProcessUserTimeLimit = CPU_USER_TICKS
            config.BasicLimitInformation.LimitFlags = flags
            if not k.SetInformationJobObject(
                self.job, self.EXTENDED_LIMIT, ctypes.byref(config), ctypes.sizeof(config),
            ):
                raise OSError("SetInformationJobObject failed")
            readback = self.query(self.EXTENDED_LIMIT, ExtendedLimits)
            self.readback = {
                "flags": int(readback.BasicLimitInformation.LimitFlags),
                "process_commit_bytes": int(readback.ProcessMemoryLimit),
                "user_cpu_100ns": int(readback.BasicLimitInformation.PerProcessUserTimeLimit),
            }
            if (self.readback["flags"] != flags
                    or self.readback["process_commit_bytes"] != (MEMORY_BYTES if limits.memory else 0)
                    or self.readback["user_cpu_100ns"] != (CPU_USER_TICKS if limits.cpu else 0)):
                raise OSError("Job Object limit readback mismatch")
        except BaseException:
            self.close()
            raise

    def query(self, kind, structure):
        result = structure()
        if not self.kernel.QueryInformationJobObject(
            self.job, kind, self.ctypes.byref(result), self.ctypes.sizeof(result), None,
        ):
            raise OSError("QueryInformationJobObject failed")
        return result

    def attach(self, child):
        # PROCESS_SET_QUOTA | PROCESS_TERMINATE; own gated direct child only.
        process = self.kernel.OpenProcess(0x0100 | 0x0001, False, child.pid)
        if not process:
            self.failure = {"stage": "open_process", "winerror": self.ctypes.get_last_error()}
            raise OSError("OpenProcess failed")
        try:
            if not self.kernel.AssignProcessToJobObject(self.job, process):
                self.failure = {"stage": "assign_job", "winerror": self.ctypes.get_last_error()}
                raise OSError("AssignProcessToJobObject failed")
            self.attached = True
        finally:
            if not self.kernel.CloseHandle(process):
                self.failure = {"stage": "close_process", "winerror": self.ctypes.get_last_error()}
                raise OSError("CloseHandle failed")

    def monitor(self, child):
        if not self.limits.cpu:
            return None
        if not self.attached:
            raise OSError("monitor without successful admission")
        accounting = self.query(self.BASIC_ACCOUNTING, self.Accounting)
        if int(accounting.TotalProcesses) != 1 or int(accounting.ActiveProcesses) > 1:
            raise OSError("unexpected job process count")
        if (int(accounting.ActiveProcesses) == 0
                or int(accounting.TotalUserTime) < CPU_USER_TICKS):
            return None
        self.watchdog["sample_user_cpu_100ns"] = int(accounting.TotalUserTime)
        # The owned, unnamed job contains only this gated direct child.
        # Keep the kernel process-time limit; this independent measured
        # termination path runs on every CPU-limited Windows invocation.
        if not self.kernel.TerminateJobObject(self.job, WATCHDOG_EXIT_CODE):
            raise OSError("TerminateJobObject watchdog failed")
        self.watchdog["termination_requested"] = True
        # Confirm termination before the generic supervisor can issue its
        # own kill and erase the attribution. Kernel termination may race.
        code = child.wait(timeout=1)
        if code == WATCHDOG_EXIT_CODE:
            return "cpu_limit"
        # Generic worker failure remains acceptable only with independent
        # Job Object evidence of native termination. A clean exit over
        # budget is rejected at final accounting below.
        return None

    def evidence(self):
        accounting = self.query(self.BASIC_ACCOUNTING, self.Accounting)
        extended = self.query(self.EXTENDED_LIMIT, self.ExtendedLimits)
        return {
            "mechanism": "windows_job", "attached": self.attached,
            "readback": self.readback, "failure": self.failure,
            "watchdog": dict(self.watchdog),
            "accounting": {
                "total_processes": int(accounting.TotalProcesses),
                "active_processes": int(accounting.ActiveProcesses),
                "terminated_due_to_limit": int(accounting.TotalTerminatedProcesses),
                "user_cpu_100ns": int(accounting.TotalUserTime),
                "kernel_cpu_100ns": int(accounting.TotalKernelTime),
                "peak_process_commit_bytes": int(extended.PeakProcessMemoryUsed),
            },
        }

    def close(self):
        if self.job:
            handle, self.job = self.job, None
            if not self.kernel.CloseHandle(handle):
                raise OSError("CloseHandle job failed")


def quota_for(limits):
    if sys.platform.startswith("linux"):
        return LinuxQuota(limits)
    if sys.platform == "win32":
        return WindowsQuota(limits)
    raise OSError("unsupported quota experiment platform")


def execute(command, body, limits=None):
    deadline = time.monotonic() + 15
    if limits is None:
        result = supervise(command, body, deadline, threading.Event())
        return result, {"mechanism": "control_no_added_quota"}
    quota = quota_for(limits)
    try:
        cancel = threading.Event()
        result = supervise(command, body, deadline, cancel, admission=quota.attach,
                           monitor=quota.monitor)
        return finish_outcome(quota, result, deadline=deadline, cancel=cancel)
    finally:
        quota.close()


def finish_outcome(quota, result, *, deadline=None, cancel=None):
    evidence = quota.evidence()
    if evidence["mechanism"] == "windows_job" and quota.attached:
        # The process handle can be signaled before Job Object accounting
        # reports zero active members. Keep the job handle and admission
        # reservation until both observations agree. This bounded settling
        # window is cleanup only, never extra execution time.
        end = time.monotonic() + CLEANUP
        accounting = evidence["accounting"]
        while (result.reaped and accounting["total_processes"] == 1
               and accounting["active_processes"] == 1):
            remaining = end - time.monotonic()
            if remaining <= 0:
                break
            time.sleep(min(POLL, remaining))
            evidence = quota.evidence()
            accounting = evidence["accounting"]
        if (not result.reaped or accounting["total_processes"] != 1
                or accounting["active_processes"] != 0):
            # Preserve actual accounting; never fabricate zero or return
            # result bytes. The caller's pool retains the uncertain slot.
            return dataclasses.replace(result, status="cleanup_failed", body=None), evidence
    # No successful bytes may escape if final accounting shows that a CPU
    # limit was exceeded between samples or the native control did not fire.
    if (quota.limits.cpu and evidence["mechanism"] == "windows_job"
            and result.status == "ok"
            and evidence["accounting"]["user_cpu_100ns"] >= CPU_USER_TICKS):
        result = dataclasses.replace(result, status="cpu_uncontained", body=None)
    # The settling window is only for cleanup. A success cannot cross the
    # original cancellation/deadline boundary while waiting for accounting.
    if result.status == "ok":
        if cancel is not None and cancel.is_set():
            result = dataclasses.replace(result, status="cancelled", body=None)
        elif deadline is not None and time.monotonic() >= deadline:
            result = dataclasses.replace(result, status="deadline", body=None)
    return result, evidence


def verify_success(result, body):
    if (result.status != "ok" or result.body != body or not result.spawned
            or not result.reaped or result.exit_code != 0):
        raise AssertionError("unexpected successful-probe outcome: " + json.dumps(summary(result)))


def verify_attached(evidence, limits):
    assert evidence["attached"] is True and evidence["failure"] is None
    readback = evidence["readback"]
    if evidence["mechanism"] == "linux_prlimit":
        expected = {}
        if limits.memory:
            expected["address_space"] = [MEMORY_BYTES, MEMORY_BYTES]
        if limits.cpu:
            expected["core_bytes"] = [0, 0]
            expected["cpu_seconds"] = [CPU_SOFT_SECONDS, CPU_HARD_SECONDS]
        assert readback == expected
    elif evidence["mechanism"] == "windows_job":
        assert readback == {
            "flags": WindowsQuota.KILL_ON_CLOSE | (
                WindowsQuota.PROCESS_MEMORY if limits.memory else 0
            ) | (WindowsQuota.PROCESS_TIME if limits.cpu else 0),
            "process_commit_bytes": MEMORY_BYTES if limits.memory else 0,
            "user_cpu_100ns": CPU_USER_TICKS if limits.cpu else 0,
        }
        assert evidence["accounting"]["total_processes"] == 1
        assert evidence["watchdog"]["enabled"] is limits.cpu
    else:
        raise AssertionError("unexpected quota mechanism")


def verify_cpu_exit(result, evidence):
    diagnostic = json.dumps({"outcome": summary(result), "quota": evidence})
    assert result.body is None, diagnostic
    assert result.spawned and result.reaped and result.observed_bytes == 0, diagnostic
    assert result.exit_code is not None and result.exit_code != 0, diagnostic
    if evidence["mechanism"] == "linux_prlimit":
        # SIGXCPU is the specific soft-budget signal; no ambiguous SIGKILL.
        assert result.status == "worker_failed", diagnostic
        assert result.exit_code == -signal.SIGXCPU, diagnostic
    elif evidence["mechanism"] == "windows_job":
        accounting = evidence["accounting"]
        assert CPU_USER_TICKS <= accounting["user_cpu_100ns"] <= CPU_EVIDENCE_MAX_TICKS, diagnostic
        assert accounting["active_processes"] == 0, diagnostic
        if result.status == "cpu_limit":
            watchdog = evidence["watchdog"]
            assert watchdog["termination_requested"] is True, diagnostic
            assert CPU_USER_TICKS <= watchdog["sample_user_cpu_100ns"] <= accounting["user_cpu_100ns"], diagnostic
            assert result.exit_code == WATCHDOG_EXIT_CODE, diagnostic
        else:
            assert result.status == "worker_failed", diagnostic
            assert accounting["terminated_due_to_limit"] == 1, diagnostic
    else:
        raise AssertionError(diagnostic)


def real_probes(worker, invocation_worker, rows):
    def run(name, command, body, limits, expected):
        try:
            result, evidence = execute(command, body, limits)
        except (OSError, RuntimeError, ValueError):
            rows[name] = {"setup_failed": True}
            raise
        rows[name] = {"outcome": summary(result), "quota": evidence}
        if limits is not None:
            verify_attached(evidence, limits)
        if expected is None:
            verify_cpu_exit(result, evidence)
        else:
            verify_success(result, expected)
            if evidence["mechanism"] == "windows_job":
                assert evidence["accounting"]["terminated_due_to_limit"] == 0

    # Same large workload succeeds without our quota, then fails under it.
    run("memory_control", (str(worker), "large"), b"run", None, b"allocated")
    run("memory_under", (str(worker), "small"), b"run", MEMORY, b"allocated")
    run("memory_over", (str(worker), "large"), b"run", MEMORY, b"denied")
    run("cpu_control", (str(worker), "cpu"), b"run", None, b"complete")
    run("cpu_over", (str(worker), "cpu"), b"run", CPU, None)
    # Real Absoluta invocation under both quotas, after the faults.
    run("invoke_recovery", (str(invocation_worker), "invoke"), b"[6,7]", BOTH, b"42")


def main():
    parser = argparse.ArgumentParser()
    suffix = ".exe" if os.name == "nt" else ""
    parser.add_argument("--worker", type=pathlib.Path, default=pathlib.Path(
        "target/release/examples/backend_resource_worker" + suffix))
    parser.add_argument("--invocation-worker", type=pathlib.Path, default=pathlib.Path(
        "target/release/examples/backend_process_worker" + suffix))
    parser.add_argument("--output", type=pathlib.Path, required=True)
    args = parser.parse_args()
    worker = args.worker.resolve(strict=True)
    invocation = args.invocation_worker.resolve(strict=True)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    rows = {}
    def digest(path):
        return hashlib.sha256(path.read_bytes()).hexdigest()
    report = {
        "protocol": "E4.4b-v2",
        "git_sha": subprocess.check_output(("git", "rev-parse", "HEAD"), text=True).strip(),
        "platform": platform.platform(), "runner_os": os.environ.get("RUNNER_OS"),
        "worker_sha256": digest(worker), "invocation_worker_sha256": digest(invocation),
        "collector_sha256": digest(pathlib.Path(__file__)),
        "supervisor_sha256": digest(pathlib.Path(__file__).with_name("backend_process_probe.py")),
        "policy": {"memory_bytes": MEMORY_BYTES, "cpu_soft_seconds_linux": CPU_SOFT_SECONDS,
                   "cpu_hard_seconds_linux": CPU_HARD_SECONDS,
                   "cpu_user_100ns_windows": CPU_USER_TICKS,
                   "cpu_evidence_max_100ns_windows": CPU_EVIDENCE_MAX_TICKS,
                   "windows_watchdog_exit_code": WATCHDOG_EXIT_CODE,
                   "supervisor_nominal_poll_seconds": POLL},
        "complete": False, "scenarios": rows,
        "note": "trusted gated direct child; Windows native limit and polling watchdog; measured ceilings only; no sandbox",
    }
    try:
        real_probes(worker, invocation, rows)
        report["complete"] = True
    finally:
        args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        print(json.dumps(report, separators=(",", ":")))


if __name__ == "__main__":
    main()
