#!/usr/bin/env python3
"""Time one command over warmups + measured runs, reporting wall time and
peak RSS as a JSON summary.

Each iteration gets a fresh run directory under --workdir; --setup is run
first (with {dir} substituted for the run directory) to stage inputs, then
the command runs with cwd set to the run directory. This isolation matters:
tools like `cobertura_split` write their outputs beside their input.

Wall time comes from time.perf_counter(); peak RSS from the child's
rusage.ru_maxrss via os.wait4, normalized to bytes (KiB on Linux, bytes
on macOS/Darwin). A non-zero exit, a signal, or a missing/empty expected
output aborts the whole run instead of producing numbers.

Usage:
    timeit.py --label NAME --scenario convert --size "512 KiB" \\
        --tool rust --input-bytes 527559 \\
        --runs 5 --warmups 1 --workdir DIR \\
        --setup 'cp /path/to/lcov.info {dir}/lcov.info' \\
        --output coverage.xml \\
        -- <command> [args...]

--output names one file relative to the run directory whose size is
recorded. Split-style commands that fan out to several files should
pass --output-glob instead (total size of all matches is recorded).
"""

import argparse
import contextlib
import json
import os
import shlex
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path


def _ru_maxrss_bytes(rusage) -> int:
    # Linux reports KiB, macOS reports bytes.
    if sys.platform == "darwin":
        return rusage.ru_maxrss
    return rusage.ru_maxrss * 1024


def _sum_output_bytes(run_dir: Path, output, output_glob) -> int:
    if output is not None:
        path = run_dir / output
        if not path.is_file() or path.stat().st_size == 0:
            raise SystemExit(
                f"error: expected non-empty output {output!r} in {run_dir} "
                "after successful run"
            )
        return path.stat().st_size
    matches = sorted(run_dir.glob(output_glob))
    if not matches or any(m.stat().st_size == 0 for m in matches):
        raise SystemExit(
            f"error: expected non-empty output matching {output_glob!r} "
            f"in {run_dir} after successful run"
        )
    return sum(m.stat().st_size for m in matches)


def _run_once(label, setup, cmd, run_dir, output, output_glob):
    if setup:
        setup_cmd = setup.replace("{dir}", str(run_dir))
        result = subprocess.run(
            setup_cmd, shell=True, cwd=run_dir,
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        )
        if result.returncode != 0:
            raise SystemExit(
                f"error: setup command failed (exit {result.returncode}) "
                f"for {label!r}: {setup}"
            )
    proc = subprocess.Popen(
        cmd, cwd=run_dir,
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
    )
    start = time.perf_counter()
    _, status, rusage = os.wait4(proc.pid, 0)
    elapsed = time.perf_counter() - start
    proc.returncode = os.waitstatus_to_exitcode(status)
    if proc.returncode != 0:
        if status & 0x7F:
            raise SystemExit(
                f"error: command for {label!r} killed by signal "
                f"{status & 0x7F}: {shlex.join(cmd)}"
            )
        raise SystemExit(
            f"error: command for {label!r} exited {proc.returncode}: "
            f"{shlex.join(cmd)}"
        )
    return {
        "wall_s": elapsed,
        "peak_rss_bytes": _ru_maxrss_bytes(rusage),
        "output_bytes": _sum_output_bytes(run_dir, output, output_glob),
    }


@contextlib.contextmanager
def _iteration_dir(label, index, workdir, keep):
    if keep:
        run_dir = workdir / f"{label}-{index}"
        if run_dir.exists():
            import shutil

            shutil.rmtree(run_dir)
        run_dir.mkdir(parents=True)
        yield run_dir
        return
    with tempfile.TemporaryDirectory(prefix=f"{label}-", dir=workdir) as tmp:
        yield Path(tmp)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--label", required=True)
    parser.add_argument("--scenario", default="")
    parser.add_argument("--size", default="")
    parser.add_argument("--tool", default="")
    parser.add_argument("--input-bytes", type=int, default=None)
    parser.add_argument("--runs", type=int, default=5)
    parser.add_argument("--warmups", type=int, default=1)
    parser.add_argument("--workdir", required=True)
    parser.add_argument("--setup", default=None)
    parser.add_argument("--output", default=None)
    parser.add_argument("--output-glob", default=None)
    parser.add_argument(
        "--keep", action="store_true", help="keep run directories instead of removing them"
    )
    parser.add_argument("cmd", nargs=argparse.REMAINDER)
    args = parser.parse_args(argv)

    if args.runs < 1:
        parser.error("--runs must be >= 1")
    if args.warmups < 0:
        parser.error("--warmups must be >= 0")
    # argparse.REMAINDER keeps the `--` separator as the first element.
    cmd = args.cmd[1:] if args.cmd[:1] == ["--"] else args.cmd
    if not cmd:
        parser.error("missing command after --")
    if bool(args.output) == bool(args.output_glob):
        parser.error("pass exactly one of --output and --output-glob")

    workdir = Path(args.workdir)
    workdir.mkdir(parents=True, exist_ok=True)

    # Discard warmup results; they fill the page cache.
    for i in range(args.warmups):
        with _iteration_dir(args.label, f"warmup-{i}", workdir, keep=False) as run_dir:
            _run_once(args.label, args.setup, cmd, run_dir, args.output, args.output_glob)

    results = []
    for i in range(args.runs):
        with _iteration_dir(args.label, i, workdir, keep=args.keep) as run_dir:
            results.append(
                _run_once(args.label, args.setup, cmd, run_dir, args.output, args.output_glob)
            )

    summary = {
        "label": args.label,
        "scenario": args.scenario,
        "size": args.size,
        "tool": args.tool,
        "input_bytes": args.input_bytes,
        "runs": len(results),
        "warmups": args.warmups,
        "cmd": cmd,
        "median_wall_s": statistics.median(r["wall_s"] for r in results),
        "median_peak_rss_bytes": int(statistics.median(r["peak_rss_bytes"] for r in results)),
        "output_bytes": results[-1]["output_bytes"],
        "results": results,
    }
    json.dump(summary, sys.stdout, indent=2)
    sys.stdout.write("\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
