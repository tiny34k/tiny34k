#!/bin/bash
# V8 版：同 rust/ 结构，extract 解析器 JS 跑在内嵌 V8（JIT）而非 QuickJS。
set -e
cd "$(dirname "$0")"
python3 gen_assets.py
export PATH="$HOME/.cargo/bin:$PATH"
RUSTFLAGS="--remap-path-prefix=$HOME=/build --remap-path-prefix=$PWD=/build/src" cargo build --release
cp target/release/tiny-v8 ../tiny-v8
strip -R .comment -R .note.gnu.build-id ../tiny-v8 2>/dev/null || true
ls -la ../tiny-v8
