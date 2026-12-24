#!/usr/bin/env python3
"""Aggregate bench/timeit.py JSON summaries into a markdown table.

Usage:
    aggregate.py RAW_JSON [RAW_JSON ...]

Rows are ordered by scenario (convert, then split), then by size, then
tool (rust, then python), and missing combinations are simply absent
(e.g. Python split rows when the pinned upstream ships no splitter).
"""

import json
import sys

SCENARIO_ORDER = {"convert": 0, "split": 1}
SIZE_ORDER = {"512 KiB": 0, "5 MiB": 1, "25 MB": 2, "100 MB": 3}
TOOL_ORDER = {"rust": 0, "python": 1}


def human_bytes(n):
    if n is None:
        return "-"
    if n >= 1024 * 1024:
        return f"{n / (1024 * 1024):.1f} MiB"
    if n >= 1024:
        return f"{n / 1024:.1f} KiB"
    return f"{n} B"


def sort_key(summary):
    return (
        SCENARIO_ORDER.get(summary.get("scenario", ""), 99),
        SIZE_ORDER.get(summary.get("size", ""), 99),
        TOOL_ORDER.get(summary.get("tool", ""), 99),
        summary.get("label", ""),
    )


def main(argv):
    if len(argv) < 2:
        print("usage: aggregate.py RAW_JSON [RAW_JSON ...]", file=sys.stderr)
        return 2
    summaries = []
    for path in argv[1:]:
        with open(path, encoding="utf-8") as handle:
            summaries.append(json.load(handle))
    summaries.sort(key=sort_key)

    print("| Scenario | Size | Tool | Input | Median wall | Median peak RSS | Output | Runs |")
    print("| -------- | ---- | ---- | ----- | ----------- | --------------- | ------ | ---- |")
    for s in summaries:
        print(
            f"| {s.get('scenario', '-')} | {s.get('size', '-')} | {s.get('tool', '-')} "
            f"| {human_bytes(s.get('input_bytes'))} "
            f"| {s['median_wall_s']:.3f} s "
            f"| {s['median_peak_rss_bytes'] / (1024 * 1024):.1f} MiB "
            f"| {human_bytes(s.get('output_bytes'))} | {s['runs']} |"
        )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
