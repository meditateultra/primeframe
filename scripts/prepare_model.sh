#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VENV="${FRAMEPICK_MODEL_VENV:-/tmp/framepick-model-venv}"
PYTHON="${PYTHON:-$HOME/.pyenv/versions/3.11.17/bin/python}"

if [[ ! -x "$VENV/bin/python" ]]; then
  uv venv --python "$PYTHON" "$VENV"
fi

uv pip install --python "$VENV/bin/python" \
  "tensorflow-cpu==2.15.1" \
  "tf2onnx==1.16.1"

"$VENV/bin/python" "$ROOT/scripts/export_nima_onnx.py" \
  --output "$ROOT/assets/models/nima_mobilenet.onnx"
