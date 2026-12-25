#!/usr/bin/env python3
"""统一小模型：一个 model.bin、一个入口、三任务头。

  --task extract    webxtract 判块抽正文（URL）
  --task firstline  文案首行具体度（文本）
  --task deai       全文去AI味（文本）
  --task all        URL: 抽正文→首行(标题)→全文AI味；文本: 首行→全文

共享特征层 shared_features()：字数/有效长度/数字/句长/连接词开头
只算一遍，firstline 与 deai 两头共用；各头任务特征（词表/套话清单）
在各自权重段里。权重全在 model.bin（TMU1，lzma分段），
extract 运行时把判块段释放到缓存目录喂 webxtract 的 JS 运行时
（index.js 是解析器代码不是权重，仍在原包里）。

用法:
  python3 model.py <URL>
  python3 model.py --task deai "一段文案……"
  python3 model.py --task firstline "候选首行"
  python3 model.py --task firstline --rank "候选1" "候选2" ...
  printf '候选1\n候选2\n' | python3 model.py --task firstline --rank -
  python3 model.py --task extract <url> [--json] [--max N]
  python3 model.py --json <URL|文本>
退出码: 0 成功; 2 正文<200字回退浏览器; 1 用法/抓取错误。
"""
import importlib.util
import json
import os
import lzma
import math
import re
import shutil
import struct
import subprocess
import sys
import time
from pathlib import Path

HOME = Path.home()
HERE = Path(__file__).parent
CONNECTORS = ("此外", "同时", "另外", "然而", "因此", "所以", "但是",
              "而且", "并且", "首先", "其次", "最后", "总之", "综上",
              "furthermore", "moreover", "additionally", "however",
              "therefore", "consequently", "ultimately", "in conclusion")


def load_sections(path=None):
    data = (path or HERE / "model.bin").read_bytes()
    assert data[:4] == b"TMU1", "model.bin 格式不对"
    (mlen,) = struct.unpack_from("<I", data, 4)
    manifest = json.loads(data[8:8 + mlen])
    payload = lzma.decompress(data[8 + mlen:])
    return {k: payload[m["offset"]:m["offset"] + m["len"]]
            for k, m in manifest.items()}, manifest


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    sys.modules[name] = mod
    spec.loader.exec_module(mod)
    return mod


# ---------- 共享特征层（两文本头共用，只算一遍） ----------
def shared_features(text):
    sents = [s for s in re.split(r"[。！？.!?\n]", text) if s.strip()]
    lens = [len(s) for s in sents] or [len(text)]
    avg = sum(lens) / len(lens)
    return {
        "n_chars": len(text),
        "n_eff": max(len(re.findall(r"[\u4e00-\u9fff]", text))
                     + 2.2 * len(re.findall(r"[A-Za-z]+", text)), 1),
        "numbers": len(re.findall(r"\d", text)),
        "sents": sents, "avg_sent_len": avg,
        "sent_cv": (math.sqrt(sum((x - avg) ** 2 for x in lens) / len(lens))
                    / avg) if avg else 0,
        "connector_starts": sum(
            1 for s in sents if s.strip().lower().startswith(CONNECTORS)),
    }


# ---------- 头1: firstline（文案首行具体度） ----------
def head_firstline(text, section):
    tiny = load_module("tiny_predict", HOME / "workspace/tiny-model/predict.py")
    tmp = HERE / ".firstline.bin"
    tmp.write_bytes(section)
    try:
        score, band = tiny.TinyModel(tmp).score(text)
    finally:
        tmp.unlink(missing_ok=True)
    return {"text": text, "score": score, "band": band}


def head_firstline_rank(texts, section):
    tiny = load_module("tiny_predict", HOME / "workspace/tiny-model/predict.py")
    tmp = HERE / ".firstline.bin"
    tmp.write_bytes(section)
    try:
        ranked = tiny.TinyModel(tmp).rank(texts)
    finally:
        tmp.unlink(missing_ok=True)
    return [{"text": t, "score": sc, "band": b} for sc, b, t in ranked]


# ---------- 头2: deai（去AI味） ----------
def parse_deai(data):
    """同 deai-tiny/predict.py load_model，但吃字节不吃文件。"""
    assert data[:6] in (b"DEAI01", b"DEAI02", b"DEAI03")
    version, off = data[:6], 6
    base, n_trees, _nf, n_cats = struct.unpack_from("<fBBB", data, off)
    off += 7
    cats, advice = [], []
    for _ in range(n_cats):
        ln = data[off]; off += 1
        cats.append(data[off:off + ln].decode()); off += ln
        ln = data[off]; off += 1
        advice.append(data[off:off + ln].decode()); off += ln
    trees = []
    for _ in range(n_trees):
        n = data[off]; off += 1
        nodes = []
        for _ in range(n):
            feat, thr, left, right, leaf = struct.unpack_from("<behhh", data, off)
            off += 9
            nodes.append((feat, thr, left, right, leaf / 200.0))
        trees.append(nodes)
    (n_phr,) = struct.unpack_from("<H", data, off); off += 2
    phrases = []
    for _ in range(n_phr):
        grade, cat, ln = data[off], data[off + 1], data[off + 2]; off += 3
        phrases.append((data[off:off + ln].decode(), grade, cats[cat],
                        advice[cat])); off += ln
    n_pat = data[off]; off += 1
    patterns = []
    for _ in range(n_pat):
        grade, cat, ln, ll = data[off], data[off + 1], data[off + 2], data[off + 3]
        off += 4
        regex = data[off:off + ln].decode(); off += ln
        label = data[off:off + ll].decode(); off += ll
        patterns.append((re.compile(regex, re.I), grade, cats[cat], label,
                         advice[cat]))
    ngrams, suffixes = {}, []
    templates = None
    if version in (b"DEAI02", b"DEAI03"):
        (n_ng,) = struct.unpack_from("<H", data, off); off += 2
        for _ in range(n_ng):
            h, w = struct.unpack_from("<Ib", data, off); off += 5
            ngrams[h] = w / 10.0
        n_suf = data[off]; off += 1
        for _ in range(n_suf):
            ln = data[off]
            w = struct.unpack_from("<b", data, off + 1)[0]
            off += 2
            suffixes.append((data[off:off + ln].decode(), w / 10.0)); off += ln
    if version == b"DEAI03":
        # 模板段（中英各1万条的编码：181模板骨架+领域词表，见 build_deai03.py）
        def read_topics(off):
            (n_t,) = struct.unpack_from("<H", data, off); off += 2
            topics = set()
            for _ in range(n_t):
                ln = data[off]; off += 1
                topics.add(data[off:off + ln].decode()); off += ln
            return topics, off
        def read_templates(off, en):
            n_t = data[off]; off += 1
            tpls = []
            for _ in range(n_t):
                grade, cat, ln = data[off], data[off + 1], data[off + 2]
                off += 3
                pre = data[off:off + ln].decode(); off += ln
                ln = data[off]; off += 1
                post = data[off:off + ln].decode(); off += ln
                tpls.append((pre, post, grade, cats[cat], advice[cat], en))
            return tpls, off
        zh_topics, off = read_topics(off)
        en_topics, off = read_topics(off)
        zh_tpl, off = read_templates(off, False)
        en_tpl, off = read_templates(off, True)
        templates = (zh_topics, en_topics, zh_tpl + en_tpl)
    return base, trees, phrases, patterns, ngrams, suffixes, templates


def head_deai(text, section, shared):
    deai = load_module("deai_predict", HOME / "workspace/deai-tiny/predict.py")
    r = deai.analyze(text, parse_deai(section))
    assert r["n_chars"] == shared["n_chars"]  # 共享层与头内统计一致
    return {"score": r["score"], "band": r["band"], "n_chars": r["n_chars"],
            "hits": r["hits"], "patterns": r["patterns"],
            "ngram_density": r["ngram_density"],
            "ngram_kinds": len(r["ngrams"])}


# ---------- 头3: extract（webxtract判块抽正文） ----------
def head_extract(url, section):
    cache = HOME / ".cache/tiny-unified"
    cache.mkdir(parents=True, exist_ok=True)
    # 解析器定位：环境变量 > 本目录 node_modules > 当前目录 node_modules。
    # 都没有就报错说明装法，不猜路径。空话检查和查AI味不依赖解析器。
    env_dist = os.environ.get("TINY34K_WEBXTRACT_DIST")
    candidates = [Path(env_dist)] if env_dist else [
        HERE / "node_modules/webxtract/dist",
        Path.cwd() / "node_modules/webxtract/dist",
        HOME / "workspace/webxtract-test/node_modules/webxtract/dist",
    ]
    dist = next((c for c in candidates if (c / "index.js").exists()), None)
    if dist is None:
        return {"error": "抽正文需要 webxtract 解析器：在 model.py 所在目录运行 "
                "npm install webxtract@0.0.6，并装好 node 或 bun；"
                "或用 TINY34K_WEBXTRACT_DIST 指定解析器 dist 目录。"
                "空话检查和查AI味不需要这一步。"}, 1
    # 三模型结构：extract 权重段在 model.bin 里，运行时把解析器 JS 里的
    # 权重 blob 换成段的 base64（作者阈值补丁一并打）。
    idx = cache / "index.js"
    # 作者阈值 0.5→0.3 是我们的优化（arXiv 作者恢复、无误报，见 gen_assets.py）
    import base64 as _b64
    seg_b64 = _b64.b64encode(section)
    raw = (dist / "index.js").read_bytes()
    assert seg_b64 in raw, "model.bin extract 段与解析器权重对不上，解析器版本变了"
    patched = raw.replace(b"p=u.filter(k=>k.p>=.5)", b"p=u.filter(k=>k.p>=.3)")
    if not idx.exists() or idx.read_bytes() != patched:
        idx.write_bytes(patched)
    runner = cache / "run.mjs"
    runner_src = (
        "import {extract} from './index.js'\n"
        "const url=process.argv[2]\n"
        "const res=await fetch(url,{redirect:'follow',"
        "signal:AbortSignal.timeout(20000),"
        "headers:{'user-agent':'Mozilla/5.0 (compatible; webxtract-local/1.0)'}})\n"
        "if(!res.ok){console.error('HTTP '+res.status);process.exit(1)}\n"
        "const html=await res.text();const t0=performance.now()\n"
        "const r=await extract(html,{url,formats:['text','markdown']})\n"
        "let authors=r.authors||[]\n"
        "if(!authors.length){authors=[...html.matchAll(/<meta[^>]+name=[\x22']citation_author[\x22'][^>]+content=[\x22']([^\x22']+)[\x22']/gi)].map(m=>m[1])}\n"
        "console.log(JSON.stringify({title:r.title||null,"
        "authors,publishedAt:r.publishedAt||null,"
        "isArticle:!!r.isArticle,language:r.language||null,"
        "confidence:r.bodyConfidence??null,images:(r.images||[]).length,"
        "bodyChars:(r.bodyText||'').trim().length,"
        "markdownChars:(r.markdown||'').length,markdown:r.markdown||'',"
        "ms:Math.round(performance.now()-t0),body:(r.bodyText||'').trim()}))\n")
    if not runner.exists() or runner.read_text() != runner_src:
        runner.write_text(runner_src)
    # bun 启动约3ms，node约88ms；有 bun 用 bun，没有回退 node
    runtime = shutil.which("bun") or "node"
    t0 = time.time()
    p = subprocess.run([runtime, str(runner), url],
                       capture_output=True, text=True, timeout=60)
    if p.returncode != 0 or not p.stdout.strip():
        return {"error": (p.stderr or p.stdout).strip()[:500]}, 1
    meta = json.loads(p.stdout)
    meta["wall_ms"] = round((time.time() - t0) * 1000)
    if meta["bodyChars"] < 200:
        meta["warning"] = "正文<200字，疑似抽取失败，建议回退浏览器"
        return meta, 2
    return meta, 0


def first_line_of(text, title=None):
    if title and title.strip():
        return title.strip()
    for ln in text.splitlines():
        if ln.strip():
            ln = ln.strip()
            if len(ln) > 90:
                return re.split(r"(?<=[。！？.!?])\s*", ln)[0].strip()
            return ln
    return ""


def run(task, source, max_chars=0, markdown=False):
    sections, manifest = load_sections()
    report = {"task": task, "source": source,
              "model": "model.bin TMU1",
              "sections": {k: m["len"] for k, m in manifest.items()}}
    code = 0
    is_url = bool(re.match(r"https?://", source))
    text, title = source.strip(), None
    if task in ("all", "extract") and is_url:
        meta, code = head_extract(source, sections["extract"])
        text = (meta.pop("body", "") or "").strip()
        title = meta.get("title")
        report["extract"] = meta
        if code == 1 or task == "extract":
            report["body_chars"] = len(text)
            shown = meta.get("markdown", "") if markdown else text
            report["body"] = shown[:max_chars] if max_chars > 0 else shown
            report["body_preview"] = text[:200]
            return report, code
    elif task == "extract":
        report["extract"] = {"error": "extract 任务需要 URL"}
        return report, 1
    if not text:
        return report, 2
    shared = shared_features(text)
    report["shared"] = {k: v for k, v in shared.items() if k != "sents"}
    if task in ("all", "firstline"):
        fl = text if task == "firstline" else first_line_of(text, title)
        report["first_line"] = head_firstline(fl, sections["firstline"])
    if task in ("all", "deai"):
        report["deai"] = head_deai(text, sections["deai"], shared)
    report["body_chars"] = len(text)
    if task == "all" and is_url:
        report["body"] = text[:max_chars] if max_chars > 0 else text
    report["body_preview"] = text[:200]
    return report, code


def human(r):
    lines = []
    ex = r.get("extract") or {}
    if ex:
        if ex.get("title"):
            lines.append(f"标题: {ex['title']}")
        if ex.get("authors"):
            lines.append(f"作者: {', '.join(ex['authors'])}")
        if ex.get("publishedAt"):
            lines.append(f"日期: {ex['publishedAt']}")
        lines.append(f"正文 {r.get('body_chars', 0)} 字"
                     f"（判块提取 {ex.get('ms', '?')}ms）")
        if ex.get("warning"):
            lines.append(f"警告: {ex['warning']}")
        if ex.get("error"):
            lines.append(f"抽取失败: {ex['error']}")
            return "\n".join(lines)
        if r.get("task") == "extract" and r.get("body") is not None:
            lines.append("---")
            lines.append(r["body"])
    if "first_line" in r:
        f = r["first_line"]
        lines.append(f"首行具体度 {f['score']:.0f} 分 {f['band']}：{f['text']}")
    if "deai" in r:
        d = r["deai"]
        lines.append(f"全文AI味 {d['score']:.0f} 分 {d['band']}"
                     f"（{d['n_chars']}字，词组命中{len(d['hits'])}处，"
                     f"骨架命中{len(d['patterns'])}处，"
                     f"n-gram碎片{d['ngram_kinds']}种/密度{d['ngram_density']}）")
        for h in d["hits"][:20]:
            lines.append(f"  [{h['start']}] 「{h['text']}」{h['cat']}·等级{h['grade']} → {h['advice']}")
        if len(d["hits"]) > 20:
            lines.append(f"  ……词组命中共{len(d['hits'])}处，只列前20")
        for h in d["patterns"][:10]:
            lines.append(f"  [{h['start']}] 「{h['text']}」{h['label']} → {h['advice']}")
    return "\n".join(lines)


if __name__ == "__main__":
    args = sys.argv[1:]
    task = "all"
    if "--task" in args:
        i = args.index("--task")
        task = args[i + 1]
        args = args[:i] + args[i + 2:]
    as_json = "--json" in args
    both = "--both" in args
    rank = "--rank" in args
    markdown = "--markdown" in args
    max_chars = 0
    if "--max" in args:
        i = args.index("--max")
        try:
            max_chars = int(args[i + 1])
        except (IndexError, ValueError):
            print(__doc__); sys.exit(1)
        args = args[:i] + args[i + 2:]
    args = [a for a in args if a not in ("--json", "--both", "--rank", "--markdown")]
    if task not in ("all", "extract", "firstline", "deai"):
        print(__doc__); sys.exit(1)
    if rank:
        if task != "firstline":
            print("--rank 只用于 --task firstline"); sys.exit(1)
        cands = args
        if not cands or cands == ["-"]:
            cands = [ln.strip() for ln in sys.stdin if ln.strip()]
        sections, _ = load_sections()
        ranked = head_firstline_rank(cands, sections["firstline"])
        if as_json:
            print(json.dumps({"task": "firstline", "rank": ranked},
                             ensure_ascii=False, indent=2))
        else:
            for i, r in enumerate(ranked, 1):
                print(f"{i:2d}. {r['score']:5.1f} {r['band']}  {r['text']}")
        sys.exit(0)
    if not args:
        print(__doc__); sys.exit(1)
    source = sys.stdin.read() if args == ["-"] else " ".join(args)
    report, code = run(task, source.strip(), max_chars=max_chars, markdown=markdown)
    if both:
        print(human(report)); print("---JSON---")
        print(json.dumps(report, ensure_ascii=False, indent=2))
    elif as_json:
        print(json.dumps(report, ensure_ascii=False, indent=2))
    else:
        print(human(report))
    sys.exit(code)
