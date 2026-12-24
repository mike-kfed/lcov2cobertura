# Benchmark: Python vs Rust

To run a benchmark simply use:

```bash
bash bench/run_benchmark.sh
```

That fetches the pinned upstream Python implementation (first run needs network), builds the Rust binaries once
(untimed), generates inputs once (untimed), times conversion and splitting, prints a combined table, and appends a dated
block to [`results.md`](results.md). Raw per-run JSON lands in `bench/data/runs/<timestamp>/`.

Options:

- `--regen` — force regeneration of all generated inputs.
- `--runs N` (default 5), `--warmups N` (default 1). Warmups fill the page cache; no cache dropping, matching the
  approach used in the original README measurements.

## What is measured

| Scenario | Input | Tools |
| -------- | ----- | ----- |
| convert | 512 KiB LCOV (`lcov-512k.info`) | `lcov2xml`, Python converter |
| convert | 5 MiB LCOV (`lcov-5m.info`) | `lcov2xml`, Python converter |
| split | 25 MB Cobertura XML (`huge-25m.xml`) | `cobertura_split`, Python splitter |
| split | 100 MB Cobertura XML (`huge-100m.xml`) | `cobertura_split`, Python splitter |

Each run reports median wall time and median peak RSS over `--runs` measured runs, plus input and output sizes. A
non-zero exit, a signal, or a missing/empty expected output aborts the suite rather than producing numbers.

## Prerequisites

- Rust toolchain (`cargo` / `rustc`) — builds `lcov2xml`, `cobertura_split`, and the two generators.
- A Python 3 interpreter with `venv` support. The pinned upstream `v2.1.1` resolves its version via
  `importlib.metadata`, so the harness installs it into an isolated venv (`bench/venv/`, git-ignored) and runs the
  installed `lcov_cobertura` console script. Upstream's `setup.cfg` still lists a `License ::` classifier that
  setuptools ≥ 80 rejects, so the venv pins `setuptools==68.0.0` (see `bench/python-pin.txt`) and installs with
  `--no-build-isolation`. The Python splitter `bench/split-by-package-int.py`, based on suggested script in a
  [gitlab work-item](https://gitlab.com/gitlab-org/gitlab/-/work_items/328772), depends on `lxml`, which
  `fetch_python.sh` installs into the same venv. The harness itself (`timeit.py`, `aggregate.py`) only needs stdlib
  Python 3.
- `git`, `shasum` or `sha256sum` (input manifest hashes).

## Inputs

- LCOV: `examples/fake_lcov.rs` - deterministic xorshift64 generator. Emits only `TN:`, `SF:`, `FN:`, `FNDA:`, `DA:`,
  `BRDA:`, `end_of_record`; no summary records, so both tools derive statistics from the primary records. Same seed ⇒
  prefix-stable: the 512 KiB file is a byte-prefix of the 5 MiB file.
- XML: `examples/fake_cobertura.rs` - deterministic; overshoots `--min-size` by at most one package. Actual sizes and
  SHA-256 hashes are recorded in every results block.

## Python side

`bench/fetch_python.sh` clones the pinned version in `bench/python-pin.txt` from
[lcov-to-cobertura-xml.git](https://github.com/eriwen/lcov-to-cobertura-xml.git) into `bench/upstream/`. Installs the
package into an isolated venv at `bench/venv/`. Verifies the scripts run and then does the measurements.
