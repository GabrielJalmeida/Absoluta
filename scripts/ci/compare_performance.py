"""Pair two release profiling executables from exact builds on one host.

Each executable checks its own output oracle. No model, HTTP or credentials.
"""
from pathlib import Path
import re
import statistics
import subprocess
import sys


PATTERN = re.compile(
    r"^F5_PROFILE workload=([a-z0-9_]+) size=(\d+) samples=(\d+) "
    r"median_ns=(\d+) p95_ns=(\d+) min_ns=(\d+) max_ns=(\d+)$"
)


def parse(stdout):
    results = {}
    for line in stdout.splitlines():
        match = PATTERN.fullmatch(line)
        if not match:
            raise ValueError("unexpected profiling output")
        name, size, samples, median, p95, low, high = match.groups()
        key = (name, int(size))
        values = tuple(map(int, (samples, median, p95, low, high)))
        n, med, tail, minimum, maximum = values
        if key in results or n != 31 or not 0 < minimum <= med <= tail <= maximum:
            raise ValueError("invalid/duplicate measurement")
        results[key] = values
    if len(results) != 21:
        raise ValueError("incomplete performance profile")
    return results


def run(executable):
    response = subprocess.run(
        [str(executable)], capture_output=True, text=True, check=True, timeout=120
    )
    if response.stderr:
        raise ValueError("unexpected profiler stderr")
    return parse(response.stdout)


def compare(before, after):
    # Alternating AB/BA blocks limits systematic warm/cold or order effects.
    groups = []
    for order in ((before, after), (after, before), (before, after), (after, before)):
        first, second = (run(exe) for exe in order)
        groups.append((first, second) if order[0] == before else (second, first))
    keys = set(groups[0][0])
    for left, right in groups:
        if set(left) != keys or set(right) != keys:
            raise ValueError("incomparable workloads")
    for name, size in sorted(keys):
        key = (name, size)
        medians = [100 * (1 - right[key][1] / left[key][1]) for left, right in groups]
        tails = [100 * (1 - right[key][2] / left[key][2]) for left, right in groups]
        print(
            f"PAIR workload={name} size={size} blocks={len(groups)} "
            f"median_reduction_pct={statistics.median(medians):.2f} "
            f"p95_reduction_pct={statistics.median(tails):.2f} "
            f"block_range_pct={min(medians):.2f}..{max(medians):.2f}"
        )


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("expected BEFORE_EXE AFTER_EXE")
    before, after = map(lambda path: Path(path).resolve(strict=True), sys.argv[1:])
    if before == after:
        raise SystemExit("provide separate build executables")
    compare(before, after)
