pub type Node = (i8, f64, i16, i16, f64);
pub type Tree = Vec<Node>;

pub fn f16(bits: u16) -> f64 {
    let sign = if bits >> 15 == 1 { -1.0 } else { 1.0 };
    let exp = ((bits >> 10) & 0x1f) as i32;
    let frac = (bits & 0x3ff) as f64;
    if exp == 0 {
        sign * (frac / 1024.0) * 2f64.powi(-14)
    } else if exp == 31 {
        if frac == 0.0 { sign * f64::INFINITY } else { f64::NAN }
    } else {
        sign * (1.0 + frac / 1024.0) * 2f64.powi(exp - 15)
    }
}

/// 节点格式同 Python struct "<behhh"：feat i8, thr f16, left/right/leaf i16。
pub fn parse_trees(data: &[u8], mut off: usize, n_trees: usize) -> (Vec<Tree>, usize) {
    let mut trees = Vec::new();
    for _ in 0..n_trees {
        let n = data[off] as usize;
        off += 1;
        let mut nodes = Vec::new();
        for _ in 0..n {
            nodes.push((
                data[off] as i8,
                f16(u16::from_le_bytes([data[off + 1], data[off + 2]])),
                i16::from_le_bytes([data[off + 3], data[off + 4]]),
                i16::from_le_bytes([data[off + 5], data[off + 6]]),
                i16::from_le_bytes([data[off + 7], data[off + 8]]) as f64 / 200.0,
            ));
            off += 9;
        }
        trees.push(nodes);
    }
    (trees, off)
}

pub fn run_trees(base: f64, trees: &[Tree], x: &[f64]) -> f64 {
    let mut total = base;
    for nodes in trees {
        let mut n = 0usize;
        while nodes[n].0 >= 0 {
            let (feat, thr, left, right, _) = nodes[n];
            n = if x[feat as usize] <= thr { left } else { right } as usize;
        }
        total += nodes[n].4;
    }
    total.clamp(0.0, 100.0)
}

/// Python round(x, 1) 银行家舍入。
pub fn round1(x: f64) -> f64 {
    (x * 10.0).round_ties_even() / 10.0
}

pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// JSON 数字：整数不带小数点（同 JS JSON.stringify），其余最短表示。
pub fn json_num(x: f64) -> String {
    if x == x.trunc() && x.abs() < 1e15 {
        format!("{}", x as i64)
    } else {
        let s = format!("{x}");
        s
    }
}

pub fn b64_encode(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

pub const CONNECTORS: &[&str] = &[
    "此外", "同时", "另外", "然而", "因此", "所以", "但是", "而且", "并且",
    "首先", "其次", "最后", "总之", "综上", "furthermore", "moreover",
    "additionally", "however", "therefore", "consequently", "ultimately",
    "in conclusion",
];

pub struct Shared {
    pub n_chars: usize,
    pub n_eff: f64,
    pub numbers: usize,
    pub avg_sent_len: f64,
    pub sent_cv: f64,
    pub connector_starts: usize,
}

pub fn split_sents(text: &str) -> Vec<&str> {
    text.split(|c| "。！？.!?\n".contains(c))
        .filter(|s| !s.trim().is_empty())
        .collect()
}

pub fn shared_features(text: &str) -> Shared {
    let sents = split_sents(text);
    let lens: Vec<f64> = if sents.is_empty() {
        vec![text.chars().count() as f64]
    } else {
        sents.iter().map(|s| s.chars().count() as f64).collect()
    };
    let avg = lens.iter().sum::<f64>() / lens.len() as f64;
    let cv = if avg != 0.0 {
        (lens.iter().map(|x| (x - avg).powi(2)).sum::<f64>() / lens.len() as f64).sqrt() / avg
    } else {
        0.0
    };
    let cjk = text.chars().filter(|&c| c >= '\u{4e00}' && c <= '\u{9fff}').count();
    let en_words = count_en_words(text);
    Shared {
        n_chars: text.chars().count(),
        n_eff: (cjk as f64 + 2.2 * en_words as f64).max(1.0),
        numbers: text.chars().filter(|c| c.is_ascii_digit()).count(),
        avg_sent_len: avg,
        sent_cv: cv,
        connector_starts: sents
            .iter()
            .filter(|s| {
                let t = s.trim().to_lowercase();
                CONNECTORS.iter().any(|c| t.starts_with(c))
            })
            .count(),
    }
}

pub fn count_en_words(text: &str) -> usize {
    let mut n = 0;
    let mut in_word = false;
    for c in text.chars() {
        if c.is_ascii_alphabetic() {
            if !in_word {
                n += 1;
                in_word = true;
            }
        } else {
            in_word = false;
        }
    }
    n
}
