#!/usr/bin/env python3
"""生成 Rust 资产：三段权重 .bin、QuickJS 版 index.qjs、词表 words.rs。
权重源头是 ../model.bin，解析器源头是 webxtract dist/index.js，
词表源头是 ../bun/words.json（由 tiny-model/features.py 生成）。"""
import importlib.util
import json
import re
from pathlib import Path

HERE = Path(__file__).parent
spec = importlib.util.spec_from_file_location("m", HERE.parent / "model.py")
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)
sections, _ = m.load_sections()
assets = HERE / "assets"
assets.mkdir(exist_ok=True)
for k, v in sections.items():
    (assets / f"{k}.bin").write_bytes(v)
print({k: len(v) for k, v in sections.items()})

parser_src = Path.home().joinpath(
    "workspace/webxtract-test/node_modules/webxtract/dist/index.js")
if not parser_src.exists():
    print("webxtract source not found, keep committed assets/index.qjs")
    src = None
else:
    src = parser_src.read_text()
    # 去掉 node import，垫片 prelude.js 提供 Ji/pc/Buffer/URL/atob
    src, n = re.subn(r'import\{[^}]*\}from"node:[^"]*";?', "", src)
    assert n == 2, f"node import 应为2处，实际{n}"
    old = 'pc(new URL("./tiny.bin",import.meta.url))'
    assert old in src, "tiny.bin 读取点没找到，解析器版本变了"
    src = src.replace(old, 'Buffer.from(EXTRACT_B64,"base64")')
    src, n = re.subn(r'export\{jt as ExtractError,yc as extract,Rf as extractMany,qi as modelVersion\};?',
                     "globalThis.extract=yc;", src)
    assert n == 1, f"export 应为1处，实际{n}"
    (assets / "index.qjs").write_text((HERE / "prelude.js").read_text() + "\n" + src)
    print("index.qjs", (assets / "index.qjs").stat().st_size)

words_path = HERE.parent / "bun/words.json"
if not words_path.exists():
    print("bun/words.json not found, keep committed assets/words.rs")
    raise SystemExit(0)
words = json.loads(words_path.read_text())
lines = []
for k, v in words.items():
    items = ", ".join(json.dumps(x, ensure_ascii=False) for x in v)
    lines.append(f"pub static {k}: &[&str] = &[{items}];")
(assets / "words.rs").write_text("\n".join(lines) + "\n")
print("words.rs", {k: len(v) for k, v in words.items()})
