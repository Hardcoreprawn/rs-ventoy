#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

required_tools=(cargo qemu-system-x86_64 dd xxd timeout)
optional_tools=(jq)

missing=0

echo "[check] local prerequisite check"
echo "[check] repo: $ROOT_DIR"

for tool in "${required_tools[@]}"; do
    if command -v "$tool" >/dev/null 2>&1; then
        echo "[ok] $tool: $(command -v "$tool")"
    else
        echo "[missing] $tool"
        missing=1
    fi
done

for tool in "${optional_tools[@]}"; do
    if command -v "$tool" >/dev/null 2>&1; then
        echo "[ok] optional $tool: $(command -v "$tool")"
    else
        echo "[warn] optional tool not found: $tool"
    fi
done

if command -v cargo >/dev/null 2>&1; then
    echo "[info] cargo: $(cargo --version)"
fi
if command -v qemu-system-x86_64 >/dev/null 2>&1; then
    echo "[info] qemu: $(qemu-system-x86_64 --version | head -1)"
fi

if [[ $missing -ne 0 ]]; then
    echo "[fail] missing required tools"
    exit 1
fi

echo "[pass] prerequisites look good"