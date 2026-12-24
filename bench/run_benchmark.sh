#!/bin/bash
# Single entry point for the Python-vs-Rust benchmark: fetch the pinned
# upstream, build once (untimed), generate inputs once (untimed), time
# conversion + splitting, print the combined table, and append a dated
# block to bench/results.md.
#
# Usage: bash bench/run_benchmark.sh [--regen] [--runs N] [--warmups N]
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
DATA_DIR="$SCRIPT_DIR/data"
WORK_DIR="$DATA_DIR/work"
UPSTREAM_DIR="$SCRIPT_DIR/upstream"
VENV_DIR="$SCRIPT_DIR/venv"
RESULTS_FILE="$SCRIPT_DIR/results.md"
SEED=42

REGEN=false
RUNS=5
WARMUPS=1

while [[ $# -gt 0 ]]; do
    case "$1" in
        --regen)
            REGEN=true
            shift
            ;;
        --runs)
            RUNS="$2"
            shift 2
            ;;
        --warmups)
            if [[ $# -lt 2 ]]; then echo "error: --warmups requires a value" >&2; exit 2; fi
            WARMUPS="$2"
            shift 2
            ;;
        -h|--help)
            sed -n '2,6p' "$0"
            exit 0
            ;;
        *)
            echo "error: unknown argument: $1" >&2
            exit 2
            ;;
    esac
done

if [[ "$WARMUPS" =~ ^[0-9]+$ ]] || [[ "$WARMUPS" == "0" ]]; then :; else
    echo "error: --warmups must be a non-negative integer" >&2; exit 2
fi
if [[ "$RUNS" =~ ^[0-9]+$ ]] && [[ "$RUNS" -ge 1 ]]; then :; else
    echo "error: --runs must be a positive integer" >&2; exit 2
fi

# --- helpers -------------------------------------------------------------

# Replace the home directory prefix of a path by `~` so results.md never
# leaks the username (e.g. /Users/<name>/... -> ~/...).
redact_path() {
    local path="$1"
    if [[ -n "${HOME:-}" && "$path" == "$HOME"/* ]]; then
        echo "~${path#"$HOME"}"
    else
        echo "$path"
    fi
}

# Host info without the hostname. `uname -a` is
# "<system> <hostname> ..." on macOS (Darwin first) and
# "<hostname> <system> ..." on Linux, so drop the first field, and a
# second field too when the first was the system name.
redact_host() {
    local info="$1"
    local first="${info%% *}"
    if [[ "$info" != *" "* ]]; then
        echo
        return
    fi
    if [[ -n "$(uname -s 2>/dev/null)" && "$first" == "$(uname -s 2>/dev/null)" ]]; then
        info="${info#* }"
        info="${info#* }"
    else
        info="${info#* }"
    fi
    echo "$info"
}

file_size() {
    wc -c < "$1" | tr -d ' '
}

sha256_of() {
    if command -v shasum >/dev/null 2>&1; then
        shasum -a 256 "$1" | awk '{print $1}'
    else
        sha256sum "$1" | awk '{print $1}'
    fi
}

cpu_info() {
    if command -v sysctl >/dev/null 2>&1; then
        sysctl -n machdep.cpu.brand_string 2>/dev/null || echo unknown
    elif [[ -f /proc/cpuinfo ]]; then
        grep -m1 'model name' /proc/cpuinfo | cut -d: -f2- | sed 's/^ //'
    else
        echo unknown
    fi
}

memory_info() {
    if command -v sysctl >/dev/null 2>&1; then
        local bytes
        bytes="$(sysctl -n hw.memsize 2>/dev/null || echo 0)"
        echo "$((bytes / 1024 / 1024)) MiB"
    elif [[ -f /proc/meminfo ]]; then
        grep '^MemTotal:' /proc/meminfo
    else
        echo unknown
    fi
}

cpu_count() {
    if command -v nproc >/dev/null 2>&1; then
        nproc
        return
    fi
    if command -v sysctl >/dev/null 2>&1; then
        sysctl -n hw.ncpu 2>/dev/null
        return
    fi
    echo unknown
}

expected_manifest() {
    cat <<EOF
seed=$SEED
lcov-512k.info target_bytes=524288
lcov-5m.info target_bytes=5242880
huge-25m.xml min_size=25000000
huge-100m.xml min_size=100000000
generator examples/fake_lcov.rs sha256=$(sha256_of "$ROOT/examples/fake_lcov.rs")
generator examples/fake_cobertura.rs sha256=$(sha256_of "$ROOT/examples/fake_cobertura.rs")
rustc=$(rustc --version)
EOF
}

generate_inputs() {
    echo "generating inputs into $DATA_DIR"
    mkdir -p "$DATA_DIR"
    "$ROOT/target/release/examples/fake_lcov" "$DATA_DIR/lcov-512k.info" \
        --target-bytes 524288 --seed "$SEED"
    "$ROOT/target/release/examples/fake_lcov" "$DATA_DIR/lcov-5m.info" \
        --target-bytes 5242880 --seed "$SEED"
    "$ROOT/target/release/examples/fake_cobertura" "$DATA_DIR/huge-25m.xml" \
        --min-size 25000000
    "$ROOT/target/release/examples/fake_cobertura" "$DATA_DIR/huge-100m.xml" \
        --min-size 100000000
    expected_manifest > "$DATA_DIR/manifest.txt"
}

# --- fetch + build -------------------------------------------------------

bash "$SCRIPT_DIR/fetch_python.sh"

# shellcheck disable=SC1090
source "$SCRIPT_DIR/python-pin.txt"

echo "building (untimed)"
cargo build --release --bins \
    --example fake_cobertura --example fake_lcov --manifest-path "$ROOT/Cargo.toml"

# --- inputs --------------------------------------------------------------

if [[ "$REGEN" == true ]]; then
    generate_inputs
elif [[ ! -f "$DATA_DIR/manifest.txt" || ! -f "$DATA_DIR/lcov-512k.info" \
    || ! -f "$DATA_DIR/lcov-5m.info" || ! -f "$DATA_DIR/huge-25m.xml" \
    || ! -f "$DATA_DIR/huge-100m.xml" ]]; then
    generate_inputs
else
    expected_manifest > "$DATA_DIR/.manifest.expected"
    if ! diff -q "$DATA_DIR/.manifest.expected" "$DATA_DIR/manifest.txt" >/dev/null; then
        echo "input manifest mismatch; regenerating inputs"
        generate_inputs
    else
        rm -f "$DATA_DIR/.manifest.expected"
        echo "reusing generated inputs in $DATA_DIR"
    fi
fi
rm -f "$DATA_DIR/.manifest.expected"

LCOV_512K="$DATA_DIR/lcov-512k.info"
LCOV_5M="$DATA_DIR/lcov-5m.info"
HUGE_25M="$DATA_DIR/huge-25m.xml"
HUGE_100M="$DATA_DIR/huge-100m.xml"

# --- preflight -----------------------------------------------------------

# Rust entry points must at least answer --help.
"$ROOT/target/release/lcov2xml" --help >/dev/null
"$ROOT/target/release/cobertura_split" --help >/dev/null

# Converter runs from the venv that fetch_python.sh installed the
# pinned upstream into. v2.1.1 resolves its version via
# importlib.metadata, so it must be an installed package, not a bare
# script; the harness uses the installed console script.
CONVERTER="$VENV_DIR/bin/lcov_cobertura"
PY_BIN="$VENV_DIR/bin/python"
if [[ ! -x "$CONVERTER" || ! -x "$PY_BIN" ]]; then
    echo "error: no converter found in $VENV_DIR (expected $CONVERTER)" >&2
    echo "       re-run bench/fetch_python.sh and retry" >&2
    exit 1
fi

if ! "$CONVERTER" --help >/dev/null 2>&1; then
    echo "error: $CONVERTER --help failed" >&2
    exit 1
fi

# Splitter: the local bench/split-by-package-int.py (added to this repo;
# upstream tags ship no splitter). It takes no --help: a bare invocation
# prints usage and exits 1, so preflight imports lxml and smoke-tests
# the usage path instead. The splitter writes cobertura-<n>.xml into
# the destination directory passed as its second argument.
SPLITTER="$SCRIPT_DIR/split-by-package-int.py"
if [[ ! -f "$SPLITTER" ]]; then
    echo "error: splitter not found: $SPLITTER" >&2
    exit 1
fi
if ! "$PY_BIN" -c 'import lxml.etree' >/dev/null 2>&1; then
    echo "error: lxml not importable with $PY_BIN (needed by $SPLITTER)" >&2
    echo "       re-run bench/fetch_python.sh and retry" >&2
    exit 1
fi
if ! "$PY_BIN" "$SPLITTER" --help >/dev/null 2>&1; then
    echo "error: $SPLITTER --help unexpectedly failed" >&2
    exit 1
fi

UPSTREAM_HEAD="$(git -C "$UPSTREAM_DIR" rev-parse --short HEAD 2>/dev/null || echo unknown)"
GIT_HEAD="$(git -C "$ROOT" rev-parse --short HEAD 2>/dev/null || echo unknown)"

# --- timing -------------------------------------------------------------

RUN_DIR="$DATA_DIR/runs/$(date +%Y%m%d-%H%M%S)-$$"
mkdir -p "$RUN_DIR" "$WORK_DIR"

run_timeit() {
    local label="$1"; shift
    python3 "$SCRIPT_DIR/timeit.py" --label "$label" --runs "$RUNS" \
        --warmups "$WARMUPS" --workdir "$WORK_DIR" "$@" \
        > "$RUN_DIR/$label.json"
}

run_convert() {
    local label="$1" size_label="$2" input="$3" tool="$4"
    local -a cmd
    if [[ "$tool" == rust ]]; then
        cmd=("$ROOT/target/release/lcov2xml" -o coverage.xml lcov.info)
    else
        cmd=("$CONVERTER" lcov.info)
    fi
    local setup
    printf -v setup 'cp %q {dir}/lcov.info' "$input"
    run_timeit "$label" --scenario convert --size "$size_label" --tool "$tool" \
        --input-bytes "$(file_size "$input")" --setup "$setup" --output coverage.xml \
        -- "${cmd[@]}"
}

run_split() {
    local label="$1" size_label="$2" input="$3" tool="$4"
    local -a cmd
    local setup output_glob
    if [[ "$tool" == rust ]]; then
        cmd=("$ROOT/target/release/cobertura_split" huge.xml)
        printf -v setup 'cp %q {dir}/huge.xml' "$input"
        output_glob='huge-*.xml'
    else
        cmd=("$PY_BIN" "$SPLITTER" huge.xml outdir)
        # The splitter os.chdir()s into the destination, so it must exist.
        printf -v setup 'cp %q {dir}/huge.xml && mkdir -p {dir}/outdir' "$input"
        output_glob='outdir/cobertura-*.xml'
    fi
    run_timeit "$label" --scenario split --size "$size_label" --tool "$tool" \
        --input-bytes "$(file_size "$input")" --setup "$setup" \
        --output-glob "$output_glob" -- "${cmd[@]}"
}

run_convert convert-512k-rust "512 KiB" "$LCOV_512K" rust
run_convert convert-512k-python "512 KiB" "$LCOV_512K" python
run_convert convert-5m-rust "5 MiB" "$LCOV_5M" rust
run_convert convert-5m-python "5 MiB" "$LCOV_5M" python

run_split split-25m-rust "25 MB" "$HUGE_25M" rust
run_split split-25m-python "25 MB" "$HUGE_25M" python
run_split split-100m-rust "100 MB" "$HUGE_100M" rust
run_split split-100m-python "100 MB" "$HUGE_100M" python

# --- report --------------------------------------------------------------

TABLE_FILE="$RUN_DIR/table.md"
python3 "$SCRIPT_DIR/aggregate.py" "$RUN_DIR"/*.json > "$TABLE_FILE"

RUSTC_VERSION="$(rustc --version)"
CARGO_VERSION="$(cargo --version)"
HARNESS_PY_BIN="$(command -v python3)"
HARNESS_PYTHON="$("$HARNESS_PY_BIN" --version 2>&1)"
CONVERTER_PYTHON="$("$PY_BIN" --version 2>&1)"
HOST_INFO_RAW="$(uname -a)"
HOST_INFO="$(redact_host "$HOST_INFO_RAW")"
CONVERTER_DISPLAY="$(redact_path "$CONVERTER")"
PY_BIN_DISPLAY="$(redact_path "$PY_BIN")"
SPLITTER_DISPLAY="$(redact_path "$SPLITTER")"
CPU_NAME="$(cpu_info)"
CPU_NUM="$(cpu_count)"
CPU_TEXT="$CPU_NAME ($CPU_NUM cores)"
MEMORY_TEXT="$(memory_info)"

{
    if [[ ! -f "$RESULTS_FILE" ]]; then
        echo "# Benchmark results"
        echo
        echo "Appended by \`bench/run_benchmark.sh\` — one dated block per run. See \`bench/README.md\`."
        echo
    fi
    echo "## $(date '+%Y-%m-%d %H:%M %Z')"
    echo
    echo "- git HEAD: \`$GIT_HEAD\`"
    echo "- upstream: $UPSTREAM_URL @ $UPSTREAM_TAG (\`$UPSTREAM_HEAD\`)"
    echo "- rustc: \`$RUSTC_VERSION\`"
    echo "- cargo: \`$CARGO_VERSION\`"
    echo "- python (harness): \`$HARNESS_PYTHON\`"
    echo "- python (converter): \`$PY_BIN_DISPLAY\` (\`$CONVERTER_PYTHON\`)"
    echo "- host: \`$HOST_INFO\`"
    echo "- CPU: $CPU_TEXT"
    echo "- memory: $MEMORY_TEXT"
    echo "- runs: $RUNS, warmups: $WARMUPS (median reported)"
    echo "- converter: \`$CONVERTER_DISPLAY\`"
    echo "- splitter: \`$SPLITTER_DISPLAY\` (local, requires lxml)"
    echo
    echo "### Inputs"
    echo
    for f in "$LCOV_512K" "$LCOV_5M" "$HUGE_25M" "$HUGE_100M"; do
        input_size="$(file_size "$f")"
        input_sha="$(sha256_of "$f")"
        input_name="$(basename "$f")"
        echo "- \`$input_name\`: $input_size bytes, sha256 \`$input_sha\`"
    done
    echo
    echo "### Results"
    echo
    cat "$TABLE_FILE"
    echo
} >> "$RESULTS_FILE"

echo
echo "Results appended to $RESULTS_FILE"
echo "Raw per-run JSON: $RUN_DIR/"
cat "$TABLE_FILE"
