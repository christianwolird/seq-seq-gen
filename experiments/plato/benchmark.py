#!/usr/bin/env python3
"""Compare fixed, short workloads over five process-level timed trials."""

import csv
import os
from pathlib import Path
import statistics
import subprocess
import sys
import time


def trial(binary, args, env, prefix, expected):
    prefix.seek(0)
    start = time.perf_counter()
    process = subprocess.run(
        [str(binary)] + args, env=env, stdin=prefix, stdout=subprocess.PIPE,
        stderr=subprocess.PIPE, timeout=12,
    )
    elapsed = time.perf_counter() - start
    if process.returncode or process.stdout != expected:
        raise RuntimeError("{} {} failed: {}".format(binary, args, process.stderr.decode()))
    return elapsed, process.stderr


def peak_rss(binary, env, prefix, term):
    # Sample the actual executable after exec so the Python process's RSS is excluded.
    prefix.seek(0)
    with subprocess.Popen(
        [str(binary), str(term)], env=env, stdin=prefix,
        stdout=subprocess.DEVNULL, stderr=subprocess.PIPE,
    ) as process:
        status = Path("/proc/{}/status".format(process.pid))
        deadline = time.monotonic() + 12
        peak = 0
        while process.poll() is None:
            try:
                for row in status.read_text().splitlines():
                    if row.startswith("VmHWM:"):
                        peak = max(peak, int(row.split()[1]))
                        break
            except (ProcessLookupError, FileNotFoundError):
                break
            if time.monotonic() >= deadline:
                process.kill()
                raise RuntimeError("RSS probe for {} timed out".format(binary))
            time.sleep(0.01)
        _, errors = process.communicate()
        if process.returncode:
            raise RuntimeError("RSS probe for {} failed: {}".format(binary, errors.decode()))
    return peak or ""


def bench_warm(work, prefix, rows):
    configs = [
        ("folded-4", work / "parallel", {"OMP_NUM_THREADS": "4", "SEQUOIA_FOLD_RESIDUES": "1"}),
        ("cuda-device-16", work / "cuda", {"SEQUOIA_CUDA_BATCH": "16", "SEQUOIA_CUDA_REDUCE": "device"}),
    ]
    samples = {name: [] for name, _, _ in configs}
    first, last = 15996, 16001
    for _ in range(5):
        for name, binary, options in configs:
            _, log = trial(
                binary, [str(first), str(last)], dict(os.environ, **options),
                prefix, b"".join(rows[first - 1:last]),
            )
            timings = [float(line.split()[2]) for line in log.decode().splitlines()]
            if len(timings) != last - first + 1:
                raise RuntimeError("Missing per-term timings for {}".format(name))
            samples[name].append(timings)
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(("term", "implementation", "median_in_process_s"))
    for term in range(first, last + 1):
        for name, _, _ in configs:
            writer.writerow((term, name, "{:.4f}".format(
                statistics.median(run[term - first] for run in samples[name]))))


def main():
    work = Path(sys.argv[1])
    configs = [
        ("reference", work / "bands", {}),
        ("packed-1", work / "parallel", {"OMP_NUM_THREADS": "1", "SEQUOIA_FOLD_RESIDUES": "0"}),
        ("packed-2", work / "parallel", {"OMP_NUM_THREADS": "2", "SEQUOIA_FOLD_RESIDUES": "0"}),
        ("packed-4", work / "parallel", {"OMP_NUM_THREADS": "4", "SEQUOIA_FOLD_RESIDUES": "0"}),
        ("folded-4", work / "parallel", {"OMP_NUM_THREADS": "4", "SEQUOIA_FOLD_RESIDUES": "1"}),
    ]
    if (work / "cuda").is_file():
        for reduction in ("host", "device"):
            for batch in (8, 16):
                configs.append((
                    "cuda-{}-{}".format(reduction, batch), work / "cuda",
                    {"SEQUOIA_CUDA_BATCH": str(batch), "SEQUOIA_CUDA_REDUCE": reduction},
                ))
    with (work / "prefix").open("rb") as prefix:
        rows = prefix.readlines() + [b"16001 95019409778\n"]
        if sys.argv[2:] == ["warm"]:
            bench_warm(work, prefix, rows)
            return
        writer = csv.writer(sys.stdout, lineterminator="\n")
        writer.writerow(("term", "implementation", "first_s", "median_s", "peak_RSS_KiB"))
        for term in (4096, 8192, 15996, 16001):
            measurements = {name: [] for name, _, _ in configs}
            for _ in range(6):
                for name, binary, options in configs:
                    env = dict(os.environ, **options)
                    seconds, _ = trial(binary, [str(term)], env, prefix, rows[term - 1])
                    measurements[name].append(seconds)
            for name, binary, options in configs:
                samples = measurements[name]
                peak = peak_rss(binary, dict(os.environ, **options), prefix, term) if term == 16001 else ""
                writer.writerow((
                    term, name, "{:.4f}".format(samples[0]),
                    "{:.4f}".format(statistics.median(samples[1:])), peak,
                ))
            sys.stdout.flush()


if __name__ == "__main__":
    main()
