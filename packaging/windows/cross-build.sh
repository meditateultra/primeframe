#!/bin/bash
set -euo pipefail

project_dir="$(cd "$(dirname "$0")/../.." && pwd)"
export PATH="/opt/homebrew/opt/llvm/bin:/opt/homebrew/opt/lld/bin:$HOME/.cargo/bin:$PATH"
export XWIN_ARCH=x86_64
export XWIN_CACHE_DIR="${XWIN_CACHE_DIR:-${TMPDIR:-/tmp}/primeframe-xwin-cache}"
target_dir="${CARGO_TARGET_DIR:-${TMPDIR:-/tmp}/primeframe-windows-target}"
cd "$project_dir"

for tool in cargo-xwin clang-cl lld-link llvm-rc ninja makensis python3; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        echo "Missing build tool: $tool. See README.md for cross-build setup." >&2
        exit 1
    fi
done

cargo-xwin build --release --locked \
    --target x86_64-pc-windows-msvc --target-dir "$target_dir"
python3 packaging/windows/package.py "$target_dir/x86_64-pc-windows-msvc/release/primeframe.exe"
