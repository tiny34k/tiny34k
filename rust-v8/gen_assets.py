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
    # webxtract 0.0.6: 权重内嵌 JS，不再读 tiny.bin；node import 只有 brotli 解压，
    # 垫片 prelude.js 提供 Ji/Buffer/URL/atob/performance/TextEncoder
    names = re.findall(r'import\{brotliDecompressSync as (\w+)\}from"node:zlib";?', src)
    assert names, "brotli import 没找到，解析器版本变了"
    src = re.sub(r'import\{brotliDecompressSync as \w+\}from"node:zlib";?', "", src)
    src = re.sub(r'import\{[^}]*\}from"node:[^"]*";?', "", src)
    # 我们的优化（2026-12-24，12 页实测）：作者阈值 0.5→0.3。
    # 上游 0.5 把 arXiv 作者全滤掉，0.3 恢复 6/10 与 8/8 且顺序格式正确，
    # 其余 10 页无误报。正文阈值试过 0.45–0.65，0.55 起丢正文（黎曼条目
    # 丢引言段），上游 0.5 已调好，不动。
    assert src.count('p=u.filter(k=>k.p>=.5)') == 1, "作者阈值点没找到"
    src = src.replace('p=u.filter(k=>k.p>=.5)', 'p=u.filter(k=>k.p>=.3)')
    # 三模型结构不变：extract 权重段在 model.bin 里（0.0.6 权重 brotli 原样
    # 7,563 B），解析器 JS 里的权重 blob 抠掉，运行时由 Rust 注入 EXTRACT_B64。
    # 实体表 blob 是解析器数据不是模型，留着。
    import base64 as _b64
    seg_b64 = _b64.b64encode(sections["extract"]).decode()
    assert seg_b64 in src, "model.bin extract 段与解析器权重 blob 对不上"
    src = src.replace(f'Buffer.from("{seg_b64}","base64")',
                      'Buffer.from(EXTRACT_B64,"base64")')
    shim = "".join(f"var {n}=Ji;" for n in names)
    m = re.search(r'export\{[^}]*?(\w+) as extract[^}]*\};?', src)
    assert m, "export extract 没找到，解析器版本变了"
    src = src.replace(m.group(0), f"globalThis.extract={m.group(1)};")
    (assets / "index.qjs").write_text(
        (HERE / "prelude.js").read_text() + "\n" + shim + "\n" + src)
    print("index.qjs", (assets / "index.qjs").stat().st_size, "brotli names", names)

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
