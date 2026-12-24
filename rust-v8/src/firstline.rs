use crate::common::{parse_trees, round1, run_trees, Tree};
use fancy_regex::Regex;
use std::collections::HashSet;
use std::sync::OnceLock;

include!("../assets/words.rs");

fn hits(text: &str, ws: &[&str]) -> usize {
    ws.iter().filter(|w| text.contains(**w)).count()
}

/// 英文词边界命中（等价 Python re \b词\b，词表全小写）。
fn en_hits(text: &str, ws: &[&str]) -> usize {
    let low: Vec<char> = text.to_lowercase().chars().collect();
    ws.iter().filter(|w| word_boundary_find(&low, w).is_some()).count()
}

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// 在小写字符数组里找词边界包住的 w，返回起始下标。
fn word_boundary_find(low: &[char], w: &str) -> Option<usize> {
    let wc: Vec<char> = w.chars().collect();
    if wc.is_empty() || wc.len() > low.len() {
        return None;
    }
    for i in 0..=(low.len() - wc.len()) {
        if low[i..i + wc.len()] == wc[..]
            && (i == 0 || !is_word_char(low[i - 1]))
            && (i + wc.len() >= low.len() || !is_word_char(low[i + wc.len()]))
        {
            return Some(i);
        }
    }
    None
}

fn en_numbers(text: &str) -> usize {
    let low: Vec<char> = text.to_lowercase().chars().collect();
    let mut n = 0;
    for w in EN_NUMBER_WORDS {
        // 同 Python：逐个出现检查，million 前面紧跟数字的不算，命中一次即停
        let wc: Vec<char> = w.chars().collect();
        let mut start = 0;
        while start + wc.len() <= low.len() {
            match word_boundary_find(&low[start..], w) {
                Some(rel) => {
                    let i = start + rel;
                    if ["million", "billion", "trillion", "thousand"].contains(w) {
                        let before: String = low[..i].iter().collect();
                        if before.trim_end().ends_with(|c: char| c.is_ascii_digit()) {
                            start = i + 1;
                            continue;
                        }
                    }
                    n += 1;
                    break;
                }
                None => break,
            }
        }
    }
    n
}

fn en_names(text: &str) -> usize {
    static TOK: OnceLock<Regex> = OnceLock::new();
    let tok_re = TOK.get_or_init(|| Regex::new(r"[A-Za-z][A-Za-z0-9]*(?:[-'][A-Za-z]+)?").unwrap());
    let tokens: Vec<(&str, usize)> = tok_re
        .find_iter(text)
        .filter_map(|m| m.ok())
        .map(|m| (m.as_str(), m.start()))
        .collect();
    if tokens.is_empty() {
        return 0;
    }
    let cap = tokens.iter().filter(|(t, _)| t.chars().next().unwrap().is_ascii_uppercase()).count();
    let title_case = tokens.len() >= 4 && cap as f64 / tokens.len() as f64 > 0.6;
    let mut names: HashSet<&str> = HashSet::new();
    for (tok, pos) in &tokens {
        let low = tok.to_lowercase();
        let parts: Vec<&str> = low.split(|c| c == '-' || c == '\'').collect();
        if parts.iter().all(|p| EN_TITLE_STOP.contains(p) || EN_ABSTRACT_WORDS.contains(p)) {
            continue;
        }
        if tok.len() >= 2 && tok.chars().all(|c| c.is_ascii_uppercase()) {
            if !["GB", "MB", "KB", "TB"].contains(tok) {
                names.insert(tok);
            }
        } else if tok.as_bytes().windows(2).any(|w| w[0].is_ascii_lowercase() && w[1].is_ascii_uppercase()) {
            names.insert(tok);
        } else if tok.chars().next().unwrap().is_ascii_uppercase() && tok.chars().count() >= 3 {
            if title_case {
                names.insert(tok);
            } else {
                let before = text[..*pos].trim_end();
                if !before.is_empty()
                    && !".!?。！？:：".contains(before.chars().last().unwrap())
                {
                    names.insert(tok);
                }
            }
        }
    }
    names.len().min(3)
}

fn n_names(text: &str) -> usize {
    static RE1: OnceLock<Regex> = OnceLock::new();
    static RE2: OnceLock<Regex> = OnceLock::new();
    static RE3: OnceLock<Regex> = OnceLock::new();
    let re1 = RE1.get_or_init(|| {
        Regex::new(r"([\u4e00-\u9fff]{2,4})(?=(?:坐|去|说|看|问|笑|哭|走|跑|写|画|唱|发现|证明|发明|提出|指出|回答|告诉|住院|去世|出生))").unwrap()
    });
    let re2 = RE2.get_or_init(|| Regex::new(r"《[^》]{1,20}》").unwrap());
    let re3 = RE3.get_or_init(|| {
        Regex::new(r"(?:去看|探望|见到|问|告诉|给)([\u4e00-\u9fff]{2,4})(?=[，。；、的了])").unwrap()
    });
    let ok = |m: &str| {
        !NAME_STOP.contains(&m)
            && !"坐去看说问笑哭走跑写画唱他她我你这那".contains(m.chars().next().unwrap())
            && !PERSON_WORDS.iter().chain(THING_WORDS).any(|w| m.contains(w))
    };
    let mut names: HashSet<String> = HashSet::new();
    for c in re1.captures_iter(text).filter_map(|c| c.ok()) {
        let m = c.get(1).unwrap().as_str();
        if ok(m) {
            names.insert(m.to_string());
        }
    }
    for m in re2.find_iter(text).filter_map(|m| m.ok()) {
        names.insert(m.as_str().to_string());
    }
    for c in re3.captures_iter(text).filter_map(|c| c.ok()) {
        let m = c.get(1).unwrap().as_str();
        if ok(m) {
            names.insert(m.to_string());
        }
    }
    names.len() + en_names(text)
}

fn re_count(re: &Regex, text: &str) -> usize {
    re.find_iter(text).filter(|m| m.is_ok()).count()
}

pub fn extract_features(raw: &str) -> Vec<f64> {
    let text = raw.trim().lines().next().unwrap_or("").trim();
    static NUM: OnceLock<Regex> = OnceLock::new();
    static CNNUM: OnceLock<Regex> = OnceLock::new();
    static YEAR: OnceLock<Regex> = OnceLock::new();
    static GAPS: OnceLock<Vec<Regex>> = OnceLock::new();
    let num = NUM.get_or_init(|| {
        Regex::new(r"\d+(?:\.\d+)?\s*(?:%|万|亿|元|块|年|天|岁|次|个|人|倍|小时|分钟|秒|公里|米|斤|公斤)?").unwrap()
    });
    let cnnum = CNNUM.get_or_init(|| {
        Regex::new(r"[一二三四五六七八九十百千万两]+(?=(?:年|天|岁|次|个|人|元|块|倍|小时|分钟|公里|斤))").unwrap()
    });
    let year = YEAR.get_or_init(|| Regex::new(r"(?:1[89]|20)\d{2}\s*年?").unwrap());
    let gaps = GAPS.get_or_init(|| {
        GAP_PATTERNS.iter().map(|p| Regex::new(&format!("(?i){p}")).unwrap()).collect()
    });

    let n_persons = hits(text, PERSON_WORDS) + en_hits(text, EN_PERSON_WORDS);
    let n_nm = n_names(text);
    let n_things = hits(text, THING_WORDS) + en_hits(text, EN_THING_WORDS);
    let n_times = hits(text, TIME_WORDS) + en_hits(text, EN_TIME_WORDS);
    let n_numbers = re_count(num, text) + re_count(cnnum, text) + en_numbers(text);
    let n_years = re_count(year, text);
    let n_abstracts = hits(text, ABSTRACT_WORDS)
        + en_hits(text, EN_ABSTRACT_WORDS)
        + en_hits(text, EN_FILLER_PHRASES);
    let cats: Vec<bool> = gaps.iter().map(|r| r.is_match(text).unwrap_or(false)).collect();
    let n_gaps = ((cats[0] || cats[1] || cats[4]) as usize)
        + cats[2] as usize
        + cats[3] as usize
        + (cats.iter().filter(|c| **c).count() >= 4) as usize;
    let raw_chars = text.chars().filter(|c| !c.is_whitespace()).count();
    let en_words = crate::common::count_en_words(text);
    let ascii_letters = text.chars().filter(|c| c.is_ascii_alphabetic()).count();
    let n_chars = raw_chars as f64 - ascii_letters as f64 + en_words as f64 * 2.2;
    let load = n_persons.min(2) + n_nm.min(3) + n_things.min(4) + n_times.min(2) + n_numbers.min(4);
    let clauses = text.split(|c| "，。；、,.!?？！".contains(c)).filter(|c| !c.is_empty()).count();
    let uniq: HashSet<char> = text.chars().collect();
    vec![
        n_chars,
        n_persons as f64,
        n_nm as f64,
        n_things as f64,
        n_times as f64,
        n_numbers as f64,
        n_years as f64,
        n_abstracts as f64,
        n_gaps as f64,
        load as f64,
        if n_persons > 0 || n_nm > 0 { 1.0 } else { 0.0 },
        if n_nm > 0 { 1.0 } else { 0.0 },
        text.chars().filter(|c| c.is_numeric() && c.is_ascii_digit() || c.is_numeric() && ('\u{660}'..='\u{669}').contains(c)).count() as f64,
        (text.matches('，').count() + text.matches(',').count()) as f64,
        (text.matches('。').count() + text.matches('.').count()) as f64,
        if text.contains('？') || text.contains('?') { 1.0 } else { 0.0 },
        if text.contains('！') || text.contains('!') { 1.0 } else { 0.0 },
        if text.chars().any(|c| "「『\"“".contains(c)) { 1.0 } else { 0.0 },
        if text.contains('《') { 1.0 } else { 0.0 },
        en_words as f64,
        if raw_chars > 0 { uniq.len() as f64 / raw_chars as f64 } else { 0.0 },
        if clauses > 0 { n_chars / clauses as f64 } else { 0.0 },
        if text.contains('我') || word_boundary_find(&text.to_lowercase().chars().collect::<Vec<_>>(), "i").is_some()
            || word_boundary_find(&text.to_lowercase().chars().collect::<Vec<_>>(), "my").is_some() { 1.0 } else { 0.0 },
        if text.contains('[') { 1.0 } else { 0.0 },
        (n_numbers * n_numbers) as f64,
        (load * load) as f64,
        (n_chars - 50.0).max(0.0),
        (12.0 - n_chars).max(0.0),
    ]
}

pub struct Firstline {
    pub text: String,
    pub score: f64,
    pub band: &'static str,
}

fn model() -> &'static (f64, Vec<Tree>) {
    static M: OnceLock<(f64, Vec<Tree>)> = OnceLock::new();
    M.get_or_init(|| {
        let data: &[u8] = include_bytes!("../assets/firstline.bin");
        assert_eq!(&data[..4], b"TM01");
        let base = f32::from_le_bytes(data[4..8].try_into().unwrap()) as f64;
        let n_trees = u16::from_le_bytes(data[8..10].try_into().unwrap()) as usize;
        let (trees, _) = parse_trees(data, 11, n_trees);
        (base, trees)
    })
}

pub fn head_firstline(text: &str) -> Firstline {
    let (base, trees) = model();
    let x = extract_features(text);
    let s = run_trees(*base, trees, &x);
    let band = if x[9] >= 12.0 || x[5] >= 5.0 || x[8] >= 3.0 || x[0] > 70.0 {
        "过载"
    } else if s < 45.0 {
        "太空"
    } else {
        "刚好"
    };
    Firstline { text: text.to_string(), score: round1(s), band }
}
