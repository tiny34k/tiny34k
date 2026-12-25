# Tiny34K · 原34KB现22.3KB，网页抽正文，文章查AI味，帮忙写文案

[English](README.md)

一个 22,330 字节的模型文件，三件事：

- **抽正文**：给网址，抽出标题、作者、日期和正文，判块权重 7,563 B
- **空话检查**：给一句话打具体度分，0 到 100，太空、刚好、过载，641 B
- **查AI味**：中英各 10,000 条套话检测（260 核心词组 + 181 模板乘领域词），标出命中处并给改法，23,456 B

三段合计 31,660 B，lzma 分段压缩进 `model.bin` 是 22,330 B。名字里的 34K 是最早一版的大小。中间抽正文升 webxtract 0.0.6 后一度瘦到 18,757 B，这次查AI味扩到中英各 10,000 条后是 22,330 B。2 万条不逐条存：260 条核心词组逐条编，其余是 93 个中文模板乘 165 个领域词、88 个英文模板乘 194 个领域词，按模板骨架加领域槽查表匹配，任意领域填充都命中，实际匹配集大于 2 万条。不是 2 万条人工精选，这点说清。

先说清大小。说的是模型权重 `model.bin`，现在 22,330 字节。Python 版就是 `model.py` 加 `model.bin`，没有打包引擎，抽正文借 webxtract 的解析器，装了 Python 的机器直接跑，这版最接近模型本体。

其他版本是集成版。桌面二进制把权重、HTML 解析器和 V8 引擎全打进一个文件，不依赖任何外部运行时，下载就能跑，代价是 53.7 MB，其中 99.6% 是 V8 引擎，模型部分还是那 22.3KB。iOS 的 XCFramework 也是集成版，静态库里含 Rust 运行时和权重。

## 下载

Python 版，模型本体，两个文件放同一目录：

- [model.py](https://github.com/tiny34k/tiny34k/raw/main/model.py)：入口，14KB，只用标准库
- [model.bin](https://github.com/tiny34k/tiny34k/raw/main/model.bin)：22,330 字节权重

```bash
python3 model.py --task firstline --rank "候选一" "候选二"   # 空话检查，零依赖
python3 model.py --task deai "一段文案……"                    # 查AI味，零依赖
npm install webxtract@0.0.6                                        # 抽正文才需要这一步，另需 node 或 bun
python3 model.py --task extract <URL>
```

集成版，下载就能跑，不装任何运行时：

- [tiny-v8](https://github.com/tiny34k/tiny34k/raw/main/tiny-v8)：Linux x86_64 单二进制，下载后 `chmod +x tiny-v8` 直接跑
- [最新版全部产物](https://github.com/tiny34k/tiny34k/releases/latest)：自动构建，每次代码推送更新
  - [Linux x86_64](https://github.com/tiny34k/tiny34k/releases/latest/download/tiny-v8-linux-x86_64.zip) · [Linux arm64](https://github.com/tiny34k/tiny34k/releases/latest/download/tiny-v8-linux-arm64.zip) · [macOS arm64](https://github.com/tiny34k/tiny34k/releases/latest/download/tiny-v8-macos-arm64.zip) · [macOS x86_64](https://github.com/tiny34k/tiny34k/releases/latest/download/tiny-v8-macos-x86_64.zip) · [Windows x86_64](https://github.com/tiny34k/tiny34k/releases/latest/download/tiny-v8-windows-x86_64.zip)
  - [iOS XCFramework](https://github.com/tiny34k/tiny34k/releases/latest/download/tiny34k-ios-xcframework.zip) · [Python 版打包](https://github.com/tiny34k/tiny34k/releases/latest/download/tiny34k-python.zip) · [WASM](https://github.com/tiny34k/tiny34k/releases/latest/download/tiny34k.wasm)

## 用法

```bash
./tiny-v8 --task extract <URL>            # 抽正文
./tiny-v8 --task extract <URL> --json     # JSON 输出，含语言/置信度/图片数
./tiny-v8 --task extract <URL> --markdown # 正文出 Markdown，公式保留 LaTeX
./tiny-v8 --task firstline --rank "候选一" "候选二" "候选三"   # 批量打分排名
./tiny-v8 --task deai "一段文案……"        # 查AI味
echo "一段文案……" | ./tiny-v8 --task deai -   # stdin
```

退出码：0 成功，2 正文太短（小于 200 字，建议回退浏览器），1 用法或抓取错误。

实测：arXiv 论文全文 39,170 字，含网络 2.26 秒一次拿完；空话检查和查AI味 12 到 17 毫秒出分。「哈代坐出租车去看拉马努金，车牌1729，他说这数没意思」89 分刚好，「在当今快速发展的时代」17 分太空。

它只打分、查味、抽正文，不生成文案，也不提供素材。素材得自己备：真实故事、具体数据、亲身经历，这些它编不出来，编出来的首行分再高也是假的。

写文案的流程是这样：

1. 备素材。手头有网址的，用抽正文把干净文本抽下来存着，标题作者日期都在，攒成自己的素材库。
2. 备候选。拿素材写十几条候选首行，句式随便换，数字和细节留住。
3. 它排名。`--task firstline --rank` 批量打分，挑分高又不失真的那条。分数看的是具体度，空话句垫底，堆数字过载的也会标出来。
4. 写正文，再过查AI味。命中套话的地方它标位置给改法，改完再查一遍，降到 20 分以下基本是人话。


五条示例，首行都过了排名，正文都过了查AI味：

> 她离1969年登月1999年，离金字塔建成2530年。克利奥帕特拉死于公元前30年，吉萨大金字塔约公元前2560年建成，中间隔了约2530年。她死后约1999年，人类登上月球。算下来，她离登月比离金字塔建成近了500多年。我们总觉得古埃及是一个时代，其实金字塔建成时，埃及艳后还没出生，中间隔着的时间比她到今天还长。
>
> 首行 59 分

> 1843年传真专利批了，贝尔的电话专利还要等33年。亚历山大·贝恩1843年5月27日申请传真专利，贝尔1876年才拿到电话专利。传真机能传图的时候，电话还没影。后来顺序反了，电话先走进千家万户，传真等了100多年才普及。先发明的，不一定先用上。
>
> 首行 45 分

> 1932年，澳大利亚军队向鸸鹋开战，报告说打死986只后撤退。西澳大利亚农田被约2万只鸸鹋糟蹋，政府派3名士兵带2挺机枪和1万发子弹去打。鸸鹋跑得快，又散得开，机枪打不准。打了几周，报告称打死986只，部队撤退。这场仗后来被叫作鸸鹋战争，赢家是鸟。
>
> 首行 62 分

> 30轮循环，一段DNA扩增10亿倍，1983年穆利斯想出来的。PCR的道理不复杂：加热拆开双链，降温让引物贴上，再合成新链，一轮翻一倍。30轮就是2的30次方，约10亿倍。1983年穆利斯发明它，后来亲子鉴定、病毒检测、刑事取证都靠这一招。样本只要一点点，够了。
>
> 首行 64 分

> 2015年没人信莱斯特城能夺冠，赔率5000比1。上赛季他们还在保级，这个赔率和发现尼斯湖水怪差不多。结果2015-16赛季他们81分夺冠，只输3场，领先第二名阿森纳10分。5000比1的票真有人买了，博彩公司赔到提前找人谈买断。足球里最贵的一课：上赛季的排名，算不了这赛季的账。
>
> 首行 60 分

它是裁判，不是作者。素材和候选是你的，它负责把空话挑出来。

## 平台

每次代码推送，GitHub Actions 自动构建并发布到 [最新版](https://github.com/tiny34k/tiny34k/releases/latest)，直接下载，不用登录：

| 平台 | 产物 | 三个任务 |
|---|---|---|
| Linux x86_64 / arm64 | tiny-v8 二进制 | 全 |
| macOS arm64 / x86_64 | tiny-v8 二进制 | 全 |
| Windows x86_64 | tiny-v8.exe | 全 |
| iOS 真机 arm64 + 模拟器 | Tiny34K.xcframework | 空话检查、查AI味 |
| 浏览器 / Node | tiny34k.wasm | 空话检查、查AI味 |
| Python | model.py + model.bin | 全，抽正文需 webxtract |

iOS 不许 JIT，内嵌 V8 跑不起来，所以 iOS 库不带抽正文，只带两个纯 Rust 打分任务。用法：把 Tiny34K.xcframework 拖进 Xcode 工程，`include/tiny34k.h` 加进 bridging header，Swift 里直接调：

```swift
let score = tiny34k_firstline_score("哈代坐出租车去看拉马努金，车牌1729，他说这数没意思")
let json = String(cString: tiny34k_deai_json("值得注意的是，综上所述……"))
```

JSON 版返回的字符串用完调 `tiny34k_free_string` 释放。

WASM 版是给网页用的，演示页的在线试跑的就是它。一个文件 `tiny34k.wasm`，1.26 MB，权重嵌在里面，浏览器本地算，不上传文字。带空话检查和查AI味两个任务，和桌面版同分；抽正文没有，网页里抓不了别人页面，解析器也太重，那个用桌面集成版。大小账和桌面版一样：模型权重 22.3KB，1.26 MB 里大头是 Rust 运行时打包。

自己网页要用，不用下载不用部署，CDN 直链就能加载（已实测带跨域头和 wasm 类型）。把下面整段贴进页面，改输入框和显示处就行：

```html
<textarea id="text">值得注意的是，综上所述，我们要深入探讨如何赋能。</textarea>
<div id="out">模型加载中……</div>
<script type="module">
const r = await fetch('https://cdn.jsdelivr.net/gh/tiny34k/tiny34k@main/tiny34k.wasm');
const { instance } = await WebAssembly.instantiate(await r.arrayBuffer(), {});
const E = instance.exports;
function callJson(fn, text) {
  const enc = new TextEncoder().encode(text + '\0');
  const ptr = E.tiny34k_alloc(enc.length);
  new Uint8Array(E.memory.buffer, ptr, enc.length).set(enc);
  const out = E[fn](ptr);
  E.tiny34k_dealloc(ptr, enc.length);
  const buf = new Uint8Array(E.memory.buffer);
  let end = out; while (buf[end]) end++;
  const s = new TextDecoder().decode(buf.slice(out, end));
  E.tiny34k_free_string(out);
  return JSON.parse(s);
}
const box = document.getElementById('text'), out = document.getElementById('out');
function update() {
  const d = callJson('tiny34k_deai_json', box.value);
  out.textContent = `AI味 ${d.score} 分（${d.band}），命中 ${d.hits.length} 处：` +
    d.hits.map(h => `「${h.text}」${h.advice}`).join('；');
}
box.addEventListener('input', update); update();
</script>
```

空话检查换个函数名：`callJson('tiny34k_firstline_json', 一句话)` 返回 `{score, band}`，候选首行逐条打分自己排序。只要分数不要明细的用 `tiny34k_firstline_score`、`tiny34k_deai_score`，传同样的字符串指针返回一个数。

不想依赖 CDN 的，[下载 tiny34k.wasm](https://github.com/tiny34k/tiny34k/releases/latest/download/tiny34k.wasm) 放自己站上，fetch 地址换成相对路径。页面要在 https 或 localhost 打开，本地双击 file:// 打开 fetch 会被浏览器拦。Node 里也能跑，fetch 换成读文件。

## 自己编

需要 Rust 工具链。V8 官方有各平台预编译库，源码在目标机器上直接编最稳：

```bash
bash rust-v8/build.sh
```

产物 `tiny-v8`。不想自己编的，去最新版页下载自动构建的产物，桌面五种架构加 iOS XCFramework 每次代码推送自动编，冒烟测试过了才打包发布。改权重先在 Python 版 `model.py` 试，试好把新 `model.bin` 放回仓库根目录，`gen_assets.py` 会拆段生成嵌入资产，再重编。

Python 版用法见上面下载一节。

## 结构

| 段 | 能力 | 大小 |
|---|---|---|
| extract | 判块抽正文，webxtract 0.0.6 权重段，我们改过作者阈值 | 7,563 B |
| firstline | 句子具体度，9 棵决策树 | 641 B |
| deai | 去AI味，树加 260 核心词组加 181 模板（中英各1万条）加 1,689 碎片 | 23,456 B |
| model.bin | lzma 分段容器 | 22,330 B |

抽正文的 HTML 解析器来自 [webxtract](https://github.com/taehnkim/webxtract) 0.0.6（MIT），三模型结构不变：extract 权重段就在 model.bin 里，运行时注入解析器，解析器 JS 里不带权重。我们改了两处：作者阈值 0.5 降到 0.3（上游把 arXiv 作者全滤掉，降完恢复且无误报，12 页实测）；作者日期抽不到时用页面 meta 兜底。正文阈值扫过 0.45–0.65，0.55 起丢正文，上游 0.5 不动。解析器以 JS 形式内嵌，由 V8 执行；打分和查味是原生 Rust。

分数是规则口径，不是作者鉴定。空话检查 89 分「刚好」、17 分「太空」；AI味 35 分以下人话、35 到 60 有味、60 以上重灾区。扩词后样本校准：人话段 4 到 12 分，公文腔 40 到 52 分，套话密的 AI 文案 70 到 100 分。

## 许可

[MIT + NO CLAUDE（MITNC-1.0）](https://github.com/the-shop/mitnc/blob/main/LICENSE)，见 `LICENSE`：所有人可用，Anthropic 及其关联方、爬虫和模型除外。webxtract 等第三方部分仍按其原许可，见 `LICENSE-webxtract` 和 `THIRD_PARTY_LICENSES.txt`。

构建与发布由 tiny34k-builder[bot] 触发。
