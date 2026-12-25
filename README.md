# Tiny34K · was 34KB, now 22.3KB — extract article text, check AI flavor, help write copy

[中文版](README.zh.md)

One 22,330-byte model file, three jobs:

- **Extract**: give it a URL, get title, author, date and article text. Block-judging weights 7,563 B
- **Concreteness check**: score one sentence 0 to 100 — too vague, just right, overloaded. 641 B
- **AI-flavor check**: 10,000 cliché phrases each in Chinese and English (260 core phrases + 181 templates × domain words), hits marked with suggested fixes. 23,456 B

The three segments total 31,660 B; lzma-compressed per segment into `model.bin` they are 22,330 B. The 34K in the name is the size of the first version. Extraction later moved to webxtract 0.0.6 and the file shrank to 18,757 B; expanding the AI-flavor check to 10,000 phrases per language brought it to 22,330 B. The 20,000 phrases are not stored one by one: 260 core phrases are compiled individually, the rest are 93 Chinese templates × 165 domain words and 88 English templates × 194 domain words, matched by template skeleton plus domain slot, so any domain filling hits. The actual matching set is larger than 20,000. It is not 20,000 hand-picked phrases; that should be said plainly.

First, the size. It refers to the model weights, `model.bin`, now 22,330 bytes. The Python version is just `model.py` plus `model.bin`, no bundled engine; extraction borrows webxtract's parser. It runs anywhere Python does and is closest to the model itself.

The other versions are integrated builds. The desktop binary packs the weights, an HTML parser and the V8 engine into one file with no external runtime; download and run. The cost is 53.7 MB, 99.6% of it V8; the model part is still 22.3KB. The iOS XCFramework is also integrated, its static library containing the Rust runtime and weights.

## Download

Python version, the model itself, two files in one directory:

- [model.py](https://github.com/tiny34k/tiny34k/raw/main/model.py): entry point, 14KB, standard library only
- [model.bin](https://github.com/tiny34k/tiny34k/raw/main/model.bin): 22,330 bytes of weights

```bash
python3 model.py --task firstline --rank "candidate one" "candidate two"   # concreteness, zero dependencies
python3 model.py --task deai "some copy..."                                  # AI-flavor check, zero dependencies
npm install webxtract@0.0.6                                                  # only for extraction; also needs node or bun
python3 model.py --task extract <URL>
```

Integrated builds, download and run, no runtime to install:

- [tiny-v8](https://github.com/tiny34k/tiny34k/raw/main/tiny-v8): Linux x86_64 single binary; `chmod +x tiny-v8` and run
- [All artifacts in the latest release](https://github.com/tiny34k/tiny34k/releases/latest): auto-built on every code push
  - [Linux x86_64](https://github.com/tiny34k/tiny34k/releases/latest/download/tiny-v8-linux-x86_64.zip) · [Linux arm64](https://github.com/tiny34k/tiny34k/releases/latest/download/tiny-v8-linux-arm64.zip) · [macOS arm64](https://github.com/tiny34k/tiny34k/releases/latest/download/tiny-v8-macos-arm64.zip) · [macOS x86_64](https://github.com/tiny34k/tiny34k/releases/latest/download/tiny-v8-macos-x86_64.zip) · [Windows x86_64](https://github.com/tiny34k/tiny34k/releases/latest/download/tiny-v8-windows-x86_64.zip)
  - [iOS XCFramework](https://github.com/tiny34k/tiny34k/releases/latest/download/tiny34k-ios-xcframework.zip) · [Python bundle](https://github.com/tiny34k/tiny34k/releases/latest/download/tiny34k-python.zip) · [WASM](https://github.com/tiny34k/tiny34k/releases/latest/download/tiny34k.wasm)

## Usage

```bash
./tiny-v8 --task extract <URL>            # extract article text
./tiny-v8 --task extract <URL> --json     # JSON output with language/confidence/image count
./tiny-v8 --task extract <URL> --markdown # article as Markdown, formulas kept as LaTeX
./tiny-v8 --task firstline --rank "candidate one" "candidate two" "candidate three"   # batch score and rank
./tiny-v8 --task deai "some copy..."      # AI-flavor check
echo "some copy..." | ./tiny-v8 --task deai -   # stdin
```

Exit codes: 0 success, 2 article too short (under 200 characters; fall back to a browser), 1 usage or fetch error.

Measured: a full arXiv paper, 39,170 characters, in 2.26 seconds including network; concreteness and AI-flavor scores in 12 to 17 milliseconds. "Hardy took a taxi to see Ramanujan; the cab number was 1729, and he said it was dull" scores 89, just right. "In today's fast-paced world" scores 21, too vague.

It only scores, checks and extracts. It does not generate copy and does not supply material. Material is yours to gather: real stories, concrete numbers, first-hand experience. It cannot invent those, and an invented first line is fake however high it scores.

The copywriting flow:

1. Gather material. For anything with a URL, extract the clean text and keep it, title, author and date included, as your own material library.
2. Draft candidates. Write a dozen candidate first lines from the material; vary the phrasing, keep the numbers and details.
3. Let it rank. `--task firstline --rank` scores them in batch; pick the high scorer that does not distort the facts. The score measures concreteness: empty phrases sink, number-stuffed lines get flagged as overloaded.
4. Write the body, then run the AI-flavor check. Cliché hits come with positions and fixes; revise and re-check. Below 20 reads as human.

Five examples; every first line went through ranking, every body through the AI-flavor check:

> Cleopatra lived 1,999 years before the moon landing and 2,530 years after the pyramids were built. She died in 30 BC; the Great Pyramid of Giza went up around 2560 BC, some 2,530 years earlier. About 1,999 years after her death, humans landed on the moon. She is closer to the moon landing than to the pyramid by over 500 years. We file ancient Egypt under one era, but when the pyramid was built Cleopatra was not born yet, and the gap between them is longer than the gap from her to us.
>
> First line: 49

> The fax patent was granted in 1843; Bell's telephone patent came 33 years later. Alexander Bain filed for the fax on May 27, 1843; Bell got his telephone patent in 1876. When fax machines could already send images, the telephone did not exist. Then the order flipped: telephones reached every home first, and fax took another century to spread. Invented first does not mean adopted first.
>
> First line: 62

> In 1932 the Australian army declared war on emus and retreated after killing 986. Some 20,000 emus were wrecking farms in Western Australia, so the government sent 3 soldiers with 2 machine guns and 10,000 rounds. The emus ran fast and scattered wide; the guns could not hit them. After a few weeks the report claimed 986 killed and the troops withdrew. The Emu War, as it came to be called, was won by the birds.
>
> First line: 62

> 30 cycles multiply a strand of DNA a billion times; Mullis thought of it in 1983. PCR is not complicated: heat splits the double strand, cooling lets primers attach, a new strand is synthesized, each cycle doubles the count. 30 cycles is 2 to the 30th, about a billion. Mullis invented it in 1983; paternity tests, virus detection and forensic work all run on this trick. A tiny sample is enough.
>
> First line: 64

> In 2015 nobody believed Leicester City could win the league; the odds were 5,000 to 1. They had fought relegation the season before, and the odds were about the same as finding the Loch Ness monster. Then they won the 2015-16 season with 81 points, lost only 3 matches, and finished 10 points ahead of Arsenal. Some people really held those 5,000-to-1 tickets; bookmakers paid out early to stop the bleeding. Football's most expensive lesson: last season's table does not settle this season's account.
>
> First line: 80

It is a referee, not an author. The material and the candidates are yours; it picks out the empty phrases.

## Platforms

Every code push triggers GitHub Actions to build and publish to the [latest release](https://github.com/tiny34k/tiny34k/releases/latest), direct download, no login:

| Platform | Artifact | Three tasks |
|---|---|---|
| Linux x86_64 / arm64 | tiny-v8 binary | all |
| macOS arm64 / x86_64 | tiny-v8 binary | all |
| Windows x86_64 | tiny-v8.exe | all |
| iOS device arm64 + simulator | Tiny34K.xcframework | concreteness, AI-flavor |
| Browser / Node | tiny34k.wasm | concreteness, AI-flavor |
| Python | model.py + model.bin | all; extraction needs webxtract |

iOS forbids JIT, so the embedded V8 cannot run there; the iOS library omits extraction and carries the two pure-Rust scoring tasks. Drag Tiny34K.xcframework into your Xcode project, add `include/tiny34k.h` to the bridging header, and call from Swift:

```swift
let score = tiny34k_firstline_score("Hardy took a taxi to see Ramanujan; the cab number was 1729")
let json = String(cString: tiny34k_deai_json("It's worth noting that, in conclusion..."))
```

Release JSON strings with `tiny34k_free_string` when done.

The WASM build is for web pages; the demo page's live try-out runs it. One file, `tiny34k.wasm`, 1.26 MB, weights embedded, computed locally in the browser, no text uploaded. It carries concreteness and AI-flavor with the same scores as desktop; no extraction, since a web page cannot fetch other pages and the parser is too heavy — use the desktop build for that. Same size accounting as desktop: weights 22.3KB, most of the 1.26 MB is Rust runtime packaging.

To use it on your own page, no download or deployment needed; load it straight from the CDN (verified to serve CORS headers and the wasm MIME type). Paste this into a page and adapt the input box and output element:

```html
<textarea id="text">It's worth noting that, in conclusion, we should delve into how to leverage synergy.</textarea>
<div id="out">Loading model...</div>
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
  out.textContent = `AI flavor ${d.score} (${d.band}), ${d.hits.length} hits: ` +
    d.hits.map(h => `"${h.text}" ${h.advice}`).join('; ');
}
box.addEventListener('input', update); update();
</script>
```

For concreteness, swap the function name: `callJson('tiny34k_firstline_json', oneSentence)` returns `{score, band}`; score candidates one by one and sort yourself. If you only want the number, `tiny34k_firstline_score` and `tiny34k_deai_score` take the same string pointer and return a number.

To avoid the CDN, [download tiny34k.wasm](https://github.com/tiny34k/tiny34k/releases/latest/download/tiny34k.wasm) onto your own site and fetch a relative path. The page must be served over https or localhost; opening it as file:// gets fetch blocked by the browser. It also runs in Node; replace fetch with a file read.

## Build it yourself

Needs a Rust toolchain. V8 ships official prebuilt libraries per platform; building on the target machine is the reliable route:

```bash
bash rust-v8/build.sh
```

The artifact is `tiny-v8`. If you would rather not build, download the auto-built artifacts from the latest release: five desktop architectures plus the iOS XCFramework, built and smoke-tested on every code push before publishing. To change weights, prototype in the Python `model.py` first, put the new `model.bin` back in the repo root, and `gen_assets.py` splits it into embedded assets before rebuilding.

Python usage is in the Download section above.

## Structure

| Segment | Capability | Size |
|---|---|---|
| extract | block-judging extraction, webxtract 0.0.6 weights, author threshold tuned by us | 7,563 B |
| firstline | sentence concreteness, 9 decision trees | 641 B |
| deai | AI-flavor: trees + 260 core phrases + 181 templates (10,000 per language) + 1,689 fragments | 23,456 B |
| model.bin | lzma segmented container | 22,330 B |

The extraction HTML parser comes from [webxtract](https://github.com/taehnkim/webxtract) 0.0.6 (MIT); its three-model structure is unchanged: the extract weights live in model.bin and are injected into the parser at runtime, so the parser JS carries no weights. We changed two things: the author threshold from 0.5 to 0.3 (upstream filtered out every arXiv author; after the change they are back with no false positives across 12 tested pages), and a page-meta fallback when author/date extraction misses. The body threshold was swept over 0.45–0.65; body text starts dropping at 0.55, so upstream's 0.5 stays. The parser is embedded as JS and executed by V8; scoring and checking are native Rust.

Scores are rule-based, not author identification. Concreteness 89 is "just right", 21 is "too vague"; AI flavor under 35 reads human, 35 to 60 is flavored, over 60 is heavy. Calibration after the phrase expansion: human passages 4 to 12, bureaucratic prose 40 to 52, cliché-dense AI copy 70 to 100.

## License

[MIT + NO CLAUDE (MITNC-1.0)](https://github.com/the-shop/mitnc/blob/main/LICENSE), see `LICENSE`: anyone may use it, except Anthropic and its affiliates, crawlers and models. Third-party parts such as webxtract remain under their original licenses; see `LICENSE-webxtract` and `THIRD_PARTY_LICENSES.txt`.

Builds and releases are triggered by tiny34k-builder[bot].
