use crate::common::{parse_trees, round1, run_trees, split_sents, Tree, CONNECTORS};
use fancy_regex::Regex;
use std::collections::HashMap;
use std::sync::OnceLock;

pub struct Hit {
    pub text: String,
    pub start: usize,
    pub end: usize,
    pub grade: u8,
    pub cat: String,
    pub label: Option<String>,
    pub advice: String,
}

pub struct Deai {
    pub score: f64,
    pub band: &'static str,
    pub n_chars: usize,
    pub hits: Vec<Hit>,
    pub patterns: Vec<Hit>,
    pub ngram_density: f64,
    pub ngram_kinds: usize,
}

struct Model {
    base: f64,
    trees: Vec<Tree>,
    phrases: Vec<(String, u8, String, String)>,
    patterns: Vec<(Regex, u8, String, String, String)>,
    ngrams: HashMap<u32, f64>,
    suffixes: Vec<String>,
}

fn fnv1a(text: &str) -> u32 {
    let mut h: u32 = 2166136261;
    for b in text.bytes() {
        h = (h ^ b as u32).wrapping_mul(16777619);
    }
    h
}

fn model() -> &'static Model {
    static M: OnceLock<Model> = OnceLock::new();
    M.get_or_init(|| {
        let data: &[u8] = include_bytes!("../assets/deai.bin");
        let version = &data[..6];
        assert!(version == b"DEAI01" || version == b"DEAI02");
        let base = f32::from_le_bytes(data[6..10].try_into().unwrap()) as f64;
        let n_trees = data[10] as usize;
        let n_cats = data[12] as usize;
        let mut off = 13usize;
        let (mut cats, mut advice) = (Vec::new(), Vec::new());
        for _ in 0..n_cats {
            let ln = data[off] as usize;
            off += 1;
            cats.push(String::from_utf8_lossy(&data[off..off + ln]).into_owned());
            off += ln;
            let ln = data[off] as usize;
            off += 1;
            advice.push(String::from_utf8_lossy(&data[off..off + ln]).into_owned());
            off += ln;
        }
        let (trees, o) = parse_trees(data, off, n_trees);
        off = o;
        let n_phr = u16::from_le_bytes(data[off..off + 2].try_into().unwrap()) as usize;
        off += 2;
        let mut phrases = Vec::new();
        for _ in 0..n_phr {
            let (grade, cat, ln) = (data[off], data[off + 1] as usize, data[off + 2] as usize);
            off += 3;
            phrases.push((
                String::from_utf8_lossy(&data[off..off + ln]).into_owned(),
                grade,
                cats[cat].clone(),
                advice[cat].clone(),
            ));
            off += ln;
        }
        let n_pat = data[off] as usize;
        off += 1;
        let mut patterns = Vec::new();
        for _ in 0..n_pat {
            let (grade, cat, ln, ll) = (
                data[off],
                data[off + 1] as usize,
                data[off + 2] as usize,
                data[off + 3] as usize,
            );
            off += 4;
            let regex = String::from_utf8_lossy(&data[off..off + ln]).into_owned();
            off += ln;
            let label = String::from_utf8_lossy(&data[off..off + ll]).into_owned();
            off += ll;
            patterns.push((
                Regex::new(&format!("(?i){regex}")).unwrap(),
                grade,
                cats[cat].clone(),
                label,
                advice[cat].clone(),
            ));
        }
        let (mut ngrams, mut suffixes) = (HashMap::new(), Vec::new());
        if version == b"DEAI02" {
            let n_ng = u16::from_le_bytes(data[off..off + 2].try_into().unwrap()) as usize;
            off += 2;
            for _ in 0..n_ng {
                let h = u32::from_le_bytes(data[off..off + 4].try_into().unwrap());
                ngrams.insert(h, data[off + 4] as i8 as f64 / 10.0);
                off += 5;
            }
            let n_suf = data[off] as usize;
            off += 1;
            for _ in 0..n_suf {
                let ln = data[off] as usize;
                off += 2;
                suffixes.push(String::from_utf8_lossy(&data[off..off + ln]).into_owned());
                off += ln;
            }
        }
        Model { base, trees, phrases, patterns, ngrams, suffixes }
    })
}

fn char_eq_ci(a: char, b: char) -> bool {
    a == b || a.to_lowercase().eq(b.to_lowercase())
}

pub fn head_deai(text: &str) -> Deai {
    let m = model();
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len().max(1);
    let cjk = chars.iter().filter(|&&c| c >= '\u{4e00}' && c <= '\u{9fff}').count();
    let n_eff = (cjk as f64 + 2.2 * crate::common::count_en_words(text) as f64).max(1.0);

    // 词组采样：长词优先，占用标记防重复（同 Python 版）
    let mut order: Vec<usize> = (0..m.phrases.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(m.phrases[i].0.chars().count()));
    let mut occupied = vec![false; chars.len()];
    let mut hits: Vec<Hit> = Vec::new();
    for &pi in &order {
        let (phrase, grade, cat, adv) = &m.phrases[pi];
        let pc: Vec<char> = phrase.chars().collect();
        if pc.is_empty() || pc.len() > chars.len() {
            continue;
        }
        let mut start = 0;
        while start + pc.len() <= chars.len() {
            let found = (start..=(chars.len() - pc.len()))
                .find(|&i| (0..pc.len()).all(|j| char_eq_ci(chars[i + j], pc[j])));
            match found {
                None => break,
                Some(i) => {
                    if !occupied[i..i + pc.len()].iter().any(|x| *x) {
                        for j in i..i + pc.len() {
                            occupied[j] = true;
                        }
                        hits.push(Hit {
                            text: chars[i..i + pc.len()].iter().collect(),
                            start: i,
                            end: i + pc.len(),
                            grade: *grade,
                            cat: cat.clone(),
                            label: None,
                            advice: adv.clone(),
                        });
                    }
                    start = i + pc.len();
                }
            }
        }
    }
    let byte_to_char = |b: usize| text[..b].chars().count();
    let mut pat_hits: Vec<Hit> = Vec::new();
    for (regex, grade, cat, label, adv) in &m.patterns {
        for mt in regex.find_iter(text).filter_map(|x| x.ok()) {
            pat_hits.push(Hit {
                text: mt.as_str().to_string(),
                start: byte_to_char(mt.start()),
                end: byte_to_char(mt.end()),
                grade: *grade,
                cat: cat.clone(),
                label: Some(label.clone()),
                advice: adv.clone(),
            });
        }
    }
    hits.sort_by_key(|h| h.start);
    pat_hits.sort_by_key(|h| h.start);

    let sents = split_sents(text);
    let lens: Vec<f64> = if sents.is_empty() {
        vec![n as f64]
    } else {
        sents.iter().map(|s| s.chars().count() as f64).collect()
    };
    let avg = lens.iter().sum::<f64>() / lens.len() as f64;
    let cv = if avg != 0.0 {
        (lens.iter().map(|x| (x - avg).powi(2)).sum::<f64>() / lens.len() as f64).sqrt() / avg
    } else {
        0.0
    };
    let numbers = chars.iter().filter(|c| c.is_ascii_digit()).count();
    let conn = sents
        .iter()
        .filter(|s| {
            let t = s.trim().to_lowercase();
            CONNECTORS.iter().any(|c| t.starts_with(c))
        })
        .count();
    let last = sents.last().map(|s| s.to_lowercase()).unwrap_or_default();
    let ending = hits.iter().any(|h| {
        h.grade >= 2
            && (h.cat == "升华收尾" || h.cat == "连接套话")
            && last.contains(&h.text.to_lowercase())
    });

    // 字 n-gram：掩掉已命中区间
    let mut masked = vec![false; chars.len()];
    for h in hits.iter().chain(pat_hits.iter()) {
        for j in h.start..h.end.min(chars.len()) {
            masked[j] = true;
        }
    }
    let mut ng_kinds: HashMap<String, usize> = HashMap::new();
    let mut ng_weight = 0.0;
    let mut i = 0;
    while i < chars.len() {
        if ('\u{4e00}'..='\u{9fff}').contains(&chars[i]) {
            let start = i;
            while i < chars.len() && ('\u{4e00}'..='\u{9fff}').contains(&chars[i]) {
                i += 1;
            }
            for nn in [2usize, 3, 4] {
                if i - start >= nn {
                    for k in start..=(i - nn) {
                        if masked[k..k + nn].iter().any(|x| *x) {
                            continue;
                        }
                        let g: String = chars[k..k + nn].iter().collect();
                        if let Some(w) = m.ngrams.get(&fnv1a(&g)) {
                            if *w != 0.0 {
                                ng_weight += w;
                                *ng_kinds.entry(g).or_insert(0) += 1;
                            }
                        }
                    }
                }
            }
        } else {
            i += 1;
        }
    }
    let low: Vec<char> = text.to_lowercase().chars().collect();
    let mut en_words: Vec<String> = Vec::new();
    let mut i = 0;
    while i < low.len() {
        if low[i].is_ascii_lowercase() {
            let start = i;
            while i < low.len() && low[i].is_ascii_lowercase() {
                i += 1;
            }
            let w: String = low[start..i].iter().collect();
            en_words.push(w.clone());
            if w.len() >= 5 {
                for nn in [5usize, 6, 7] {
                    if w.len() >= nn {
                        for k in 0..=(w.len() - nn) {
                            if masked.get(start + k..start + k + nn).map_or(false, |s| s.iter().any(|x| *x)) {
                                continue;
                            }
                            let g = &w[k..k + nn];
                            if let Some(wt) = m.ngrams.get(&fnv1a(g)) {
                                if *wt != 0.0 {
                                    ng_weight += wt;
                                    *ng_kinds.entry(g.to_string()).or_insert(0) += 1;
                                }
                            }
                        }
                    }
                }
            }
        } else {
            i += 1;
        }
    }
    let suf_pct = if !en_words.is_empty() && !m.suffixes.is_empty() {
        en_words
            .iter()
            .filter(|w| w.len() > 5 && m.suffixes.iter().any(|s| w.ends_with(s.as_str())))
            .count() as f64
            / en_words.len() as f64
            * 100.0
    } else {
        0.0
    };
    let ngram_density = ng_weight * 100.0 / n_eff + 1.5 * suf_pct;
    let per100 = 100.0 / n_eff;
    static ORD: OnceLock<Regex> = OnceLock::new();
    let ord = ORD.get_or_init(|| Regex::new(r"第[一二三四五六七八九十]").unwrap());
    let feats = vec![
        hits.iter().map(|h| h.grade as f64).sum::<f64>() * per100,
        hits.iter().filter(|h| h.grade == 3).count() as f64 * per100,
        pat_hits.iter().map(|h| h.grade as f64).sum::<f64>() * per100,
        ord.find_iter(text).filter(|x| x.is_ok()).count() as f64,
        text.matches('—').count() as f64 * per100,
        cv,
        avg * n_eff / n as f64,
        if n_eff > 80.0 && numbers == 0 { 1.0 } else { 0.0 },
        conn as f64 / sents.len().max(1) as f64,
        if ending { 1.0 } else { 0.0 },
        hits.iter().filter(|h| h.cat == "抽象黑话").count() as f64 * per100,
        n as f64,
        ngram_density,
    ];
    let score = run_trees(m.base, &m.trees, &feats);
    Deai {
        score: round1(score),
        band: if score < 35.0 { "人话" } else if score <= 60.0 { "有味" } else { "重灾区" },
        n_chars: n,
        hits,
        patterns: pat_hits,
        ngram_density: round1(ngram_density),
        ngram_kinds: ng_kinds.len(),
    }
}
