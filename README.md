# Tiny34K · 34KB，网页抽正文，文章查AI味，帮忙写文案

一个 34,836 字节的模型文件，三件事：

- **抽正文**：给网址，抽出标题、作者、日期和正文，判块权重 33,894 B
- **空话检查**：给一句话打具体度分，0 到 100，太空、刚好、过载，641 B
- **查AI味**：中英套话词组加碎片检测，标出命中处并给改法，15,200 B

三段合计 49,735 B，lzma 分段压缩进 `model.bin` 是 34,836 B，省 30%。省的是压缩，不是砍权重，解压后三段与原文件逐字节一致，分数不退。

先说清大小。34KB 说的是模型权重 `model.bin`。Python 版就是 `model.py` 加 `model.bin`，没有打包引擎，抽正文借 webxtract 的解析器，装了 Python 的机器直接跑，这版最接近 34KB 本身。

其他版本是集成版。桌面二进制把权重、HTML 解析器和 V8 引擎全打进一个文件，不依赖任何外部运行时，下载就能跑，代价是 53.7 MB，其中 99.6% 是 V8 引擎，模型部分还是那 34KB。iOS 的 XCFramework 也是集成版，静态库里含 Rust 运行时和权重。

## 下载

Python 版，34KB 本体，两个文件放同一目录：

- [model.py](https://github.com/tiny34k/tiny34k/raw/main/model.py)：入口，14KB，只用标准库
- [model.bin](https://github.com/tiny34k/tiny34k/raw/main/model.bin)：34,836 字节权重

```bash
python3 model.py --task firstline --rank "候选一" "候选二"   # 空话检查，零依赖
python3 model.py --task deai "一段文案……"                    # 查AI味，零依赖
npm install webxtract                                        # 抽正文才需要这一步，另需 node 或 bun
python3 model.py --task extract <URL>
```

集成版，下载就能跑，不装任何运行时：

- [tiny-v8](https://github.com/tiny34k/tiny34k/raw/main/tiny-v8)：Linux x86_64 单二进制，下载后 `chmod +x tiny-v8` 直接跑
- 其他平台去仓库 Actions 页下载自动构建产物，见下面平台表

## 用法

```bash
./tiny-v8 --task extract <URL>            # 抽正文
./tiny-v8 --task extract <URL> --json     # JSON 输出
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

它是裁判，不是作者。素材和候选是你的，它负责把空话挑出来。

## 平台

每次推送，GitHub Actions 自动构建并打包，产物在仓库 Actions 页下载：

| 平台 | 产物 | 三个任务 |
|---|---|---|
| Linux x86_64 / arm64 | tiny-v8 二进制 | 全 |
| macOS arm64 / x86_64 | tiny-v8 二进制 | 全 |
| Windows x86_64 | tiny-v8.exe | 全 |
| iOS 真机 arm64 + 模拟器 | Tiny34K.xcframework | 空话检查、查AI味 |

iOS 不许 JIT，内嵌 V8 跑不起来，所以 iOS 库不带抽正文，只带两个纯 Rust 打分任务。用法：把 Tiny34K.xcframework 拖进 Xcode 工程，`include/tiny34k.h` 加进 bridging header，Swift 里直接调：

```swift
let score = tiny34k_firstline_score("哈代坐出租车去看拉马努金，车牌1729，他说这数没意思")
let json = String(cString: tiny34k_deai_json("值得注意的是，综上所述……"))
```

JSON 版返回的字符串用完调 `tiny34k_free_string` 释放。

## 自己编

需要 Rust 工具链。V8 官方有各平台预编译库，源码在目标机器上直接编最稳：

```bash
bash rust-v8/build.sh
```

产物 `tiny-v8`。不想自己编的，去仓库 Actions 页下载自动构建的产物，桌面五种架构加 iOS XCFramework 每次推送自动编，冒烟测试过了才打包。改权重先在 Python 版 `model.py` 试，试好把新 `model.bin` 放回仓库根目录，`gen_assets.py` 会拆段生成嵌入资产，再重编。

Python 版用法见上面下载一节。

## 结构

| 段 | 能力 | 大小 |
|---|---|---|
| extract | 判块抽正文，10 组 GBDT | 33,894 B |
| firstline | 句子具体度，9 棵决策树 | 641 B |
| deai | 去AI味，树加 260 词组加 1,689 碎片 | 15,200 B |
| model.bin | lzma 分段容器 | 34,836 B |

抽正文的 HTML 解析器来自 [webxtract](https://github.com/taehnkim/webxtract)（MIT），判块权重改过，阈值 0.49 调到 0.55。解析器以 JS 形式内嵌，由 V8 执行；打分和查味是原生 Rust。

分数是规则口径，不是作者鉴定。空话检查 89 分「刚好」、8 分「太空」；AI味 50 分以上有味，70 分以上重灾区。

## 许可

MIT，见 `LICENSE`。webxtract 部分见 `LICENSE-webxtract` 和 `THIRD_PARTY_LICENSES.txt`。
