use crate::common::{parse_trees, round1, run_trees, split_sents, Tree, CONNECTORS};
use fancy_regex::Regex;
use std::collections::{HashMap, HashSet};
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
    // DEAI03 模板段：领域词集 + 模板骨架 (pre, post, grade, cat, advice, en)
    zh_topics: HashSet<String>,
    en_topics: HashSet<String>,
    templates: Vec<(String, String, u8, String, String, bool)>,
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
        assert!(version == b"DEAI01" || version == b"DEAI02" || version == b"DEAI03");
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
        let (mut zh_topics, mut en_topics, mut templates) =
            (HashSet::new(), HashSet::new(), Vec::new());
        if version == b"DEAI02" || version == b"DEAI03" {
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
        if version == b"DEAI03" {
            let read_topics = |data: &[u8], mut off: usize| {
                let n_t = u16::from_le_bytes(data[off..off + 2].try_into().unwrap()) as usize;
                off += 2;
                let mut topics = HashSet::new();
                for _ in 0..n_t {
                    let ln = data[off] as usize;
                    off += 1;
                    topics.insert(String::from_utf8_lossy(&data[off..off + ln]).into_owned());
                    off += ln;
                }
                (topics, off)
            };
            let (zt, o) = read_topics(data, off);
            zh_topics = zt;
            off = o;
            let (et, o) = read_topics(data, off);
            en_topics = et;
            off = o;
            for en in [false, true] {
                let n_t = data[off] as usize;
                off += 1;
                for _ in 0..n_t {
                    let (grade, cat, ln) =
                        (data[off], data[off + 1] as usize, data[off + 2] as usize);
                    off += 3;
                    let pre = String::from_utf8_lossy(&data[off..off + ln]).into_owned();
                    off += ln;
                    let ln = data[off] as usize;
                    off += 1;
                    let post = String::from_utf8_lossy(&data[off..off + ln]).into_owned();
                    off += ln;
                    templates.push((pre, post, grade, cats[cat].clone(),
                                    advice[cat].clone(), en));
                }
            }
        }
        Model { base, trees, phrases, patterns, ngrams, suffixes,
                zh_topics, en_topics, templates }
    })
}

pub fn head_deai(text: &str) -> Deai {
    let m = model();
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len().max(1);
    let cjk = chars.iter().filter(|&&c| c >= '\u{4e00}' && c <= '\u{9fff}').count();
    let n_eff = (cjk as f64 + 2.2 * crate::common::count_en_words(text) as f64).max(1.0);

    // 候选命中统一收集（核心词组 + 模板模式），长跨度优先、等级次之，
    // 贪心去重叠（同 Python 版）。英文核心与模板都做词界检查。
    let low: Vec<char> = chars.iter()
        .map(|c| c.to_lowercase().next().unwrap_or(*c)).collect();
    let en_boundary = |i: usize, j: usize| {
        !(i > 0 && low[i - 1].is_ascii_lowercase())
            && !(j < low.len() && low[j].is_ascii_lowercase())
    };
    // (start, end, grade, cat, advice)
    let mut cands: Vec<(usize, usize, u8, &str, &str)> = Vec::new();
    for (phrase, grade, cat, adv) in &m.phrases {
        let pc: Vec<char> = phrase.chars()
            .map(|c| c.to_lowercase().next().unwrap_or(c)).collect();
        if pc.is_empty() || pc.len() > chars.len() {
            continue;
        }
        let is_en = phrase.chars().all(|c| (c as u32) < 128);
        for i in 0..=(chars.len() - pc.len()) {
            if low[i..i + pc.len()] == pc[..]
                && (!is_en || en_boundary(i, i + pc.len()))
            {
                cands.push((i, i + pc.len(), *grade, cat, adv));
            }
        }
    }
    if !m.templates.is_empty() {
        let mut zh_lens: Vec<usize> =
            m.zh_topics.iter().map(|t| t.chars().count()).collect();
        zh_lens.sort_unstable_by(|a, b| b.cmp(a));
        zh_lens.dedup();
        let mut en_lens: Vec<usize> =
            m.en_topics.iter().map(|t| t.chars().count()).collect();
        en_lens.sort_unstable_by(|a, b| b.cmp(a));
        en_lens.dedup();
        for (pre, post, grade, cat, adv, en) in &m.templates {
            let hay: &[char] = if *en { &low } else { &chars };
            let topics = if *en { &m.en_topics } else { &m.zh_topics };
            let lens = if *en { &en_lens } else { &zh_lens };
            let pre_c: Vec<char> = pre.chars().collect();
            let post_c: Vec<char> = post.chars().collect();
            if !pre_c.is_empty() {
                if pre_c.len() > hay.len() { continue; }
                for i in 0..=(hay.len() - pre_c.len()) {
                    if hay[i..i + pre_c.len()] != pre_c[..] { continue; }
                    let s0 = i + pre_c.len();
                    for &l in lens {
                        if s0 + l + post_c.len() > hay.len() { continue; }
                        let slot: String = hay[s0..s0 + l].iter().collect();
                        if topics.contains(&slot)
                            && hay[s0 + l..s0 + l + post_c.len()] == post_c[..]
                        {
                            let j = s0 + l + post_c.len();
                            if !en || en_boundary(i, j) {
                                cands.push((i, j, *grade, cat, adv));
                            }
                            break;
                        }
                    }
                }
            } else if !post_c.is_empty() && post_c.len() <= hay.len() {
                for j0 in 0..=(hay.len() - post_c.len()) {
                    if hay[j0..j0 + post_c.len()] != post_c[..] { continue; }
                    for &l in lens {
                        if j0 < l { continue; }
                        let slot: String = hay[j0 - l..j0].iter().collect();
                        if topics.contains(&slot) {
                            let (i, j) = (j0 - l, j0 + post_c.len());
                            if !en || en_boundary(i, j) {
                                cands.push((i, j, *grade, cat, adv));
                            }
                            break;
                        }
                    }
                }
            }
        }
    }
    cands.sort_by(|a, b| {
        (b.1 - b.0).cmp(&(a.1 - a.0))
            .then(b.2.cmp(&a.2))
            .then(a.0.cmp(&b.0))
    });
    let mut occupied = vec![false; chars.len()];
    let mut hits: Vec<Hit> = Vec::new();
    for (i, j, grade, cat, adv) in cands {
        if occupied[i..j].iter().any(|x| *x) {
            continue;
        }
        for k in i..j {
            occupied[k] = true;
        }
        hits.push(Hit {
            text: chars[i..j].iter().collect(),
            start: i,
            end: j,
            grade,
            cat: cat.to_string(),
            label: None,
            advice: adv.to_string(),
        });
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
