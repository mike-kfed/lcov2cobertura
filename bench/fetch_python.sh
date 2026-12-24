#!/bin/bash
# Fetch the pinned upstream Python implementation into bench/upstream/
# and install it into an isolated venv at bench/venv/.
#
# The pin (URL + tag) lives in bench/python-pin.txt. An existing clone is
# reused offline when it already matches the pin; a clone at a different
# ref is discarded and re-fetched so the pin always wins. The venv is
# rebuilt whenever its recorded pin (tag + setuptools version) does not
# match the current pin.
#
# v2.1.1 needs package metadata at runtime (it resolves its version via
# importlib.metadata), so the converter is installed with pip rather
# than run as a bare script. Its setup.cfg still lists a `License ::`
# classifier that setuptools >= 80 rejects, so the venv is pinned to an
# older setuptools and the install runs with --no-build-isolation.
# bench/split-by-package-int.py additionally needs lxml, which is
# installed into the same venv.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
PIN_FILE="$SCRIPT_DIR/python-pin.txt"
UPSTREAM_DIR="$SCRIPT_DIR/upstream"
VENV_DIR="$SCRIPT_DIR/venv"
MARKER_FILE="$VENV_DIR/.bench-marker"

if [[ ! -f "$PIN_FILE" ]]; then
    echo "error: pin file not found: $PIN_FILE" >&2
    exit 1
fi

# shellcheck disable=SC1090
source "$PIN_FILE"
if [[ -z "${UPSTREAM_URL:-}" || -z "${UPSTREAM_TAG:-}" || -z "${SETUPTOOLS_PIN:-}" ]]; then
    echo "error: $PIN_FILE must define UPSTREAM_URL, UPSTREAM_TAG and SETUPTOOLS_PIN" >&2
    exit 1
fi

if [[ -d "$UPSTREAM_DIR/.git" ]]; then
    current_tag="$(git -C "$UPSTREAM_DIR" describe --tags --exact-match 2>/dev/null || true)"
    if [[ "$current_tag" == "$UPSTREAM_TAG" ]]; then
        echo "reusing existing upstream clone at $UPSTREAM_DIR ($UPSTREAM_TAG)"
    else
        echo "existing upstream clone is not at $UPSTREAM_TAG (found '${current_tag:-unknown}'); re-cloning" >&2
        rm -rf "$UPSTREAM_DIR"
    fi
fi

if [[ ! -d "$UPSTREAM_DIR/.git" ]]; then
    echo "cloning $UPSTREAM_URL at $UPSTREAM_TAG into $UPSTREAM_DIR"
    git clone --depth 1 --branch "$UPSTREAM_TAG" "$UPSTREAM_URL" "$UPSTREAM_DIR"
    echo "upstream clone ready: $UPSTREAM_TAG ($(git -C "$UPSTREAM_DIR" rev-parse --short HEAD))"
fi

VENV_PYTHON="$VENV_DIR/bin/python"
EXPECTED_MARKER="$UPSTREAM_TAG setuptools==$SETUPTOOLS_PIN lxml"
if [[ -x "$VENV_PYTHON" && -f "$MARKER_FILE" ]] && grep -qx "$EXPECTED_MARKER" "$MARKER_FILE" \
    && "$VENV_PYTHON" -m lcov_cobertura --help >/dev/null 2>&1 \
    && "$VENV_PYTHON" -c 'import lxml' >/dev/null 2>&1; then
    echo "reusing existing venv at $VENV_DIR ($EXPECTED_MARKER)"
    exit 0
fi

if [[ -d "$VENV_DIR" ]]; then
    echo "venv at $VENV_DIR does not match $EXPECTED_MARKER; rebuilding" >&2
    rm -rf "$VENV_DIR"
fi

BASE_PYTHON="${PYTHON:-python3}"
if ! command -v "$BASE_PYTHON" >/dev/null 2>&1; then
    echo "error: base Python interpreter not found: $BASE_PYTHON (set PYTHON=/path/to/python3)" >&2
    exit 1
fi

echo "creating venv at $VENV_DIR from $BASE_PYTHON"
"$BASE_PYTHON" -m venv "$VENV_DIR"

echo "installing pinned build toolchain (setuptools==$SETUPTOOLS_PIN)"
"$VENV_PYTHON" -m pip install --quiet --upgrade pip
"$VENV_PYTHON" -m pip install --quiet "setuptools==$SETUPTOOLS_PIN" "setuptools_scm[toml]>=6.2" wheel

echo "installing $UPSTREAM_TAG into venv"
"$VENV_PYTHON" -m pip install --quiet --no-build-isolation "$UPSTREAM_DIR"

# Dependency of bench/split-by-package-int.py (not part of upstream).
echo "installing lxml into venv"
"$VENV_PYTHON" -m pip install --quiet lxml

printf '%s\n' "$EXPECTED_MARKER" > "$MARKER_FILE"
echo "venv ready: $VENV_DIR"
echo "converter: $("$VENV_PYTHON" -m lcov_cobertura --version 2>&1)"
