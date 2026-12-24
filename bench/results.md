# Benchmark results

Appended by `bench/run_benchmark.sh` — one dated block per run. See `bench/README.md`.

## 2026-12-24 17:31 CET

- git HEAD: `b9ee933`
- upstream: https://github.com/eriwen/lcov-to-cobertura-xml.git @ v2.1.1 (`85f51df`)
- rustc: `rustc 1.100.1 (20ddd0171 2026-11-25)`
- cargo: `cargo 1.100.1 (3acc79c0c 2026-11-05)`
- python (harness): `Python 3.15.3`
- python (converter): `~/projects/lcov2cobertura/bench/venv/bin/python` (`Python 3.15.3`)
- host: `25.6.0 Darwin Kernel Version 25.6.0: Fri Nov 20 16:07:52 PST 2026; root:xnu-12377.161.15.702.20~3/RELEASE_ARM64_T6041 arm64`
- CPU: Apple M4 Pro (14 cores)
- memory: 49152 MiB
- runs: 5, warmups: 1 (median reported)
- converter: `~/projects/lcov2cobertura/bench/venv/bin/lcov_cobertura`
- splitter: `~/projects/lcov2cobertura/bench/split-by-package-int.py` (local, requires lxml)

### Inputs

- `lcov-512k.info`: 527559 bytes, sha256 `1582aefeb714bf0447e04f874ced0d6d8dd639a4249b73273bd2109a6500d755`
- `lcov-5m.info`: 5246475 bytes, sha256 `7adab20efa27369d6d50f2fe35896d1a2c5de285019a87413d813c4706d6502e`
- `huge-25m.xml`: 25102540 bytes, sha256 `3dfffdb8f7f5629fb168019426fef53a8b40f5f9aa7fbd882a1ee76e5e026ee8`
- `huge-100m.xml`: 100091520 bytes, sha256 `9d169e45ef602ba2832b36bbc931b9d592101a6aaf77313fe5299fb2a2f642bc`

### Results

| Scenario | Size | Tool | Input | Median wall | Median peak RSS | Output | Runs |
| -------- | ---- | ---- | ----- | ----------- | --------------- | ------ | ---- |
| convert | 512 KiB | rust | 515.2 KiB | 0.225 s | 5.3 MiB | 2.8 MiB | 5 |
| convert | 512 KiB | python | 515.2 KiB | 0.408 s | 120.4 MiB | 2.0 MiB | 5 |
| convert | 5 MiB | rust | 5.0 MiB | 2.340 s | 28.3 MiB | 28.3 MiB | 5 |
| convert | 5 MiB | python | 5.0 MiB | 4.572 s | 969.0 MiB | 20.4 MiB | 5 |
| split | 25 MB | rust | 23.9 MiB | 0.041 s | 11.3 MiB | 20.8 MiB | 5 |
| split | 25 MB | python | 23.9 MiB | 0.349 s | 580.5 MiB | 24.0 MiB | 5 |
| split | 100 MB | rust | 95.5 MiB | 0.149 s | 11.3 MiB | 82.8 MiB | 5 |
| split | 100 MB | python | 95.5 MiB | 1.259 s | 2249.8 MiB | 95.5 MiB | 5 |

