use tiny34k::common::{json_escape, json_num, shared_features, Shared};
use tiny34k::deai::{head_deai, Deai, Hit};
use tiny34k::extract::{head_extract, Extract};
use tiny34k::firstline::{head_firstline, Firstline};
use std::io::Read;

struct Report {
    task: String,
    source: String,
    extract: Option<Extract>,
    first_line: Option<Firstline>,
    deai: Option<Deai>,
    shared: Option<Shared>,
    body: Option<String>,
    body_chars: usize,
    body_preview: String,
    markdown_flag: bool,
}

fn first_line_of(text: &str, title: &Option<String>) -> String {
    if let Some(t) = title {
        if !t.trim().is_empty() {
            return t.trim().to_string();
        }
    }
    for ln in text.lines() {
        let ln = ln.trim();
        if !ln.is_empty() {
            if ln.chars().count() > 90 {
                let mut end = ln.len();
                let bytes: Vec<(usize, char)> = ln.char_indices().collect();
                for (i, (pos, c)) in bytes.iter().enumerate() {
                    if "。！？.!?".contains(*c) {
                        if let Some((next_pos, _)) = bytes.get(i + 1) {
                            if ln[*next_pos..].starts_with(|ch: char| ch.is_whitespace()) {
                                end = pos + c.len_utf8();
                                break;
                            }
                        }
                    }
                }
                return ln[..end].trim().to_string();
            }
            return ln.to_string();
        }
    }
    String::new()
}

fn truncate_chars(s: &str, max: usize) -> String {
    if max > 0 {
        s.chars().take(max).collect()
    } else {
        s.to_string()
    }
}

fn run(task: &str, source: &str, max_chars: usize, markdown_flag: bool) -> (Report, i32) {
    let mut report = Report {
        task: task.to_string(),
        source: source.to_string(),
        extract: None,
        first_line: None,
        deai: None,
        shared: None,
        body: None,
        body_chars: 0,
        body_preview: String::new(),
        markdown_flag,
    };
    let mut code = 0;
    let is_url = source.starts_with("http://") || source.starts_with("https://");
    let mut text = source.trim().to_string();
    let mut title: Option<String> = None;
    if (task == "all" || task == "extract") && is_url {
        let (ex, c) = head_extract(source);
        code = c;
        text = ex.body.trim().to_string();
        title = ex.title.clone();
        report.extract = Some(ex);
        if code == 1 || task == "extract" {
            report.body_chars = text.chars().count();
            let shown = if markdown_flag {
                report.extract.as_ref().map(|e| e.markdown.clone()).unwrap_or_default()
            } else {
                text.clone()
            };
            report.body = Some(truncate_chars(&shown, max_chars));
            report.body_preview = text.chars().take(200).collect();
            return (report, code);
        }
    } else if task == "extract" {
        report.extract = Some(Extract {
            title: None,
            authors: vec![],
            published_at: None,
            is_article: false,
            body: String::new(),
            markdown: String::new(),
            language: None,
            confidence: None,
            images: 0,
            ms: 0,
            wall_ms: 0,
            error: Some("extract 任务需要 URL".to_string()),
        });
        return (report, 1);
    }
    if text.is_empty() {
        return (report, 2);
    }
    report.shared = Some(shared_features(&text));
    if task == "all" || task == "firstline" {
        let fl = if task == "firstline" {
            text.clone()
        } else {
            first_line_of(&text, &title)
        };
        report.first_line = Some(head_firstline(&fl));
    }
    if task == "all" || task == "deai" {
        report.deai = Some(head_deai(&text));
    }
    report.body_chars = text.chars().count();
    if task == "all" && is_url {
        report.body = Some(truncate_chars(&text, max_chars));
    }
    report.body_preview = text.chars().take(200).collect();
    (report, code)
}

fn human(r: &Report) -> String {
    let mut lines: Vec<String> = Vec::new();
    if let Some(ex) = &r.extract {
        if let Some(t) = &ex.title {
            if !t.is_empty() {
                lines.push(format!("标题: {t}"));
            }
        }
        if !ex.authors.is_empty() {
            lines.push(format!("作者: {}", ex.authors.join(", ")));
        }
        if let Some(d) = &ex.published_at {
            lines.push(format!("日期: {d}"));
        }
        lines.push(format!("正文 {} 字（判块提取 {}ms）", r.body_chars, ex.ms));
        if r.body_chars < 200 && ex.error.is_none() {
            lines.push("警告: 正文<200字，疑似抽取失败，建议回退浏览器".to_string());
        }
        if let Some(e) = &ex.error {
            lines.push(format!("抽取失败: {e}"));
            return lines.join("\n");
        }
        if r.task == "extract" {
            if let Some(b) = &r.body {
                lines.push("---".to_string());
                lines.push(b.clone());
            }
        }
    }
    if let Some(f) = &r.first_line {
        lines.push(format!("首行具体度 {:.0} 分 {}：{}", f.score, f.band, f.text));
    }
    if let Some(d) = &r.deai {
        lines.push(format!(
            "全文AI味 {:.0} 分 {}（{}字，词组命中{}处，骨架命中{}处，n-gram碎片{}种/密度{:.1}）",
            d.score, d.band, d.n_chars, d.hits.len(), d.patterns.len(), d.ngram_kinds,
            d.ngram_density
        ));
        for h in d.hits.iter().take(20) {
            lines.push(format!(
                "  [{}] 「{}」{}·等级{} → {}",
                h.start, h.text, h.cat, h.grade, h.advice
            ));
        }
        if d.hits.len() > 20 {
            lines.push(format!("  ……词组命中共{}处，只列前20", d.hits.len()));
        }
        for h in d.patterns.iter().take(10) {
            lines.push(format!(
                "  [{}] 「{}」{} → {}",
                h.start,
                h.text,
                h.label.as_deref().unwrap_or(""),
                h.advice
            ));
        }
    }
    lines.join("\n")
}

fn hit_json(h: &Hit, with_label: bool) -> String {
    let label = if with_label {
        format!(",\"label\":{}", json_escape(h.label.as_deref().unwrap_or("")))
    } else {
        String::new()
    };
    format!(
        "{{\"text\":{},\"start\":{},\"end\":{},\"grade\":{},\"cat\":{}{},\"advice\":{}}}",
        json_escape(&h.text), h.start, h.end, h.grade, json_escape(&h.cat), label,
        json_escape(&h.advice)
    )
}

fn report_json(r: &Report) -> String {
    let mut parts: Vec<String> = vec![
        format!("\"task\":{}", json_escape(&r.task)),
        format!("\"source\":{}", json_escape(&r.source)),
        "\"model\":\"model.bin TMU1 (rust)\"".to_string(),
    ];
    if let Some(ex) = &r.extract {
        let authors: Vec<String> = ex.authors.iter().map(|a| json_escape(a)).collect();
        let mut ex_parts = vec![
            format!(
                "\"title\":{}",
                ex.title.as_ref().map(|t| json_escape(t)).unwrap_or("null".into())
            ),
            format!("\"authors\":[{}]", authors.join(",")),
            format!(
                "\"publishedAt\":{}",
                ex.published_at.as_ref().map(|t| json_escape(t)).unwrap_or("null".into())
            ),
            format!("\"isArticle\":{}", ex.is_article),
            format!("\"bodyChars\":{}", ex.body.trim().chars().count()),
            format!(
                "\"language\":{}",
                ex.language.as_ref().map(|t| json_escape(t)).unwrap_or("null".into())
            ),
            format!(
                "\"confidence\":{}",
                ex.confidence.map(json_num).unwrap_or("null".into())
            ),
            format!("\"images\":{}", ex.images),
            format!("\"markdownChars\":{}", ex.markdown.chars().count()),
            format!("\"ms\":{}", ex.ms),
            format!("\"wall_ms\":{}", ex.wall_ms),
        ];
        if r.body_chars < 200 && ex.error.is_none() {
            ex_parts.push("\"warning\":\"正文<200字，疑似抽取失败，建议回退浏览器\"".into());
        }
        if let Some(e) = &ex.error {
            ex_parts.push(format!("\"error\":{}", json_escape(e)));
        }
        parts.push(format!("\"extract\":{{{}}}", ex_parts.join(",")));
    }
    if let Some(s) = &r.shared {
        parts.push(format!(
            "\"shared\":{{\"n_chars\":{},\"n_eff\":{},\"numbers\":{},\"avg_sent_len\":{},\"sent_cv\":{},\"connector_starts\":{}}}",
            s.n_chars, json_num(s.n_eff), s.numbers, json_num(s.avg_sent_len),
            json_num(s.sent_cv), s.connector_starts
        ));
    }
    if let Some(f) = &r.first_line {
        parts.push(format!(
            "\"first_line\":{{\"text\":{},\"score\":{},\"band\":{}}}",
            json_escape(&f.text), json_num(f.score), json_escape(f.band)
        ));
    }
    if let Some(d) = &r.deai {
        let hits: Vec<String> = d.hits.iter().map(|h| hit_json(h, false)).collect();
        let pats: Vec<String> = d.patterns.iter().map(|h| hit_json(h, true)).collect();
        parts.push(format!(
            "\"deai\":{{\"score\":{},\"band\":{},\"n_chars\":{},\"hits\":[{}],\"patterns\":[{}],\"ngram_density\":{},\"ngram_kinds\":{}}}",
            json_num(d.score), json_escape(d.band), d.n_chars, hits.join(","),
            pats.join(","), json_num(d.ngram_density), d.ngram_kinds
        ));
    }
    parts.push(format!("\"body_chars\":{}", r.body_chars));
    if let Some(b) = &r.body {
        parts.push(format!("\"body\":{}", json_escape(b)));
    }
    parts.push(format!("\"body_preview\":{}", json_escape(&r.body_preview)));
    format!("{{{}}}", parts.join(","))
}

const USAGE: &str = "用法:\n  ./tiny-v8 <URL>\n  ./tiny-v8 --task deai \"一段文案……\"\n  ./tiny-v8 --task firstline [--rank] \"候选1\" \"候选2\" ...\n  ./tiny-v8 --task extract <url> [--json] [--markdown] [--max N]\n退出码: 0 成功; 2 正文<200字回退浏览器; 1 用法/抓取错误。";

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut task = "all".to_string();
    if let Some(i) = args.iter().position(|a| a == "--task") {
        if i + 1 >= args.len() {
            println!("{USAGE}");
            std::process::exit(1);
        }
        task = args[i + 1].clone();
        args.drain(i..=i + 1);
    }
    let as_json = args.iter().any(|a| a == "--json");
    let both = args.iter().any(|a| a == "--both");
    let rank = args.iter().any(|a| a == "--rank");
    let markdown_flag = args.iter().any(|a| a == "--markdown");
    let mut max_chars = 0usize;
    if let Some(i) = args.iter().position(|a| a == "--max") {
        match args.get(i + 1).and_then(|v| v.parse().ok()) {
            Some(v) => max_chars = v,
            None => {
                println!("{USAGE}");
                std::process::exit(1);
            }
        }
        args.drain(i..=i + 1);
    }
    args.retain(|a| !["--json", "--both", "--rank", "--markdown"].contains(&a.as_str()));
    if !["all", "extract", "firstline", "deai"].contains(&task.as_str()) {
        println!("{USAGE}");
        std::process::exit(1);
    }
    if rank {
        if task != "firstline" {
            println!("--rank 只用于 --task firstline");
            std::process::exit(1);
        }
        let mut cands = args;
        if cands.is_empty() || cands == ["-"] {
            let mut buf = String::new();
            std::io::stdin().read_to_string(&mut buf).unwrap();
            cands = buf.lines().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        }
        let mut ranked: Vec<Firstline> = cands.iter().map(|t| head_firstline(t)).collect();
        ranked.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap());
        if as_json {
            let items: Vec<String> = ranked
                .iter()
                .map(|r| {
                    format!(
                        "{{\"text\":{},\"score\":{},\"band\":{}}}",
                        json_escape(&r.text), json_num(r.score), json_escape(r.band)
                    )
                })
                .collect();
            println!("{{\"task\":\"firstline\",\"rank\":[{}]}}", items.join(","));
        } else {
            for (i, r) in ranked.iter().enumerate() {
                println!("{:2}. {:5.1} {}  {}", i + 1, r.score, r.band, r.text);
            }
        }
        return;
    }
    if args.is_empty() {
        println!("{USAGE}");
        std::process::exit(1);
    }
    let source = if args == ["-"] {
        let mut buf = String::new();
        std::io::stdin().read_to_string(&mut buf).unwrap();
        buf
    } else {
        args.join(" ")
    };
    let (report, code) = run(&task, source.trim(), max_chars, markdown_flag);
    if both {
        println!("{}", human(&report));
        println!("---JSON---");
        println!("{}", report_json(&report));
    } else if as_json {
        println!("{}", report_json(&report));
    } else {
        println!("{}", human(&report));
    }
    std::process::exit(code);
}
