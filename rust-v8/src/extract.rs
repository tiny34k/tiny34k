use crate::common::b64_encode;
use std::io::Read;
use std::sync::Once;
use std::time::{Duration, Instant};

pub struct Extract {
    pub title: Option<String>,
    pub authors: Vec<String>,
    pub published_at: Option<String>,
    pub is_article: bool,
    pub body: String,
    pub ms: u128,
    pub wall_ms: u128,
    pub error: Option<String>,
}

fn brotli_cb(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let arr = match v8::Local::<v8::Array>::try_from(args.get(0)) {
        Ok(a) => a,
        Err(_) => return,
    };
    let mut input = Vec::with_capacity(arr.length() as usize);
    for i in 0..arr.length() {
        let v = arr.get_index(scope, i).unwrap();
        input.push(v.integer_value(scope).unwrap_or(0) as u8);
    }
    let mut out = Vec::new();
    let mut reader = brotli::Decompressor::new(&input[..], 4096);
    let _ = reader.read_to_end(&mut out);
    let len = out.len();
    let backing = v8::ArrayBuffer::new_backing_store_from_vec(out).make_shared();
    let ab = v8::ArrayBuffer::with_backing_store(scope, &backing);
    if let Some(u8arr) = v8::Uint8Array::new(scope, ab, 0, len) {
        rv.set(u8arr.into());
    }
}

fn init_v8() {
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        let platform = v8::new_default_platform(0, false).make_shared();
        v8::V8::initialize_platform(platform);
        v8::V8::initialize();
    });
}

fn run_extract_js(html: &str, url: &str) -> Result<String, String> {
    init_v8();
    let isolate = &mut v8::Isolate::new(Default::default());
    v8::scope!(let handle_scope, isolate);
    let context = v8::Context::new(handle_scope, Default::default());
    let scope = &v8::ContextScope::new(handle_scope, context);
    let global = context.global(scope);
    let set_str = |k: &str, v: &str| -> Result<(), String> {
        let key = v8::String::new(scope, k).unwrap();
        let val = v8::String::new(scope, v).ok_or("string too large")?;
        global.set(scope, key.into(), val.into());
        Ok(())
    };
    set_str("EXTRACT_B64", &b64_encode(include_bytes!("../assets/extract.bin")))?;
    set_str("__html", html)?;
    set_str("__url", url)?;
    let tmpl = v8::FunctionTemplate::new(scope, brotli_cb);
    let func = tmpl.get_function(scope).ok_or("host function failed")?;
    let key = v8::String::new(scope, "__brotli").unwrap();
    global.set(scope, key.into(), func.into());

    let code = concat!(
        include_str!("../assets/index.qjs"),
        "\nglobalThis.__out=null;globalThis.__err=null;",
        "extract(__html,{url:__url}).then(r=>{__out=JSON.stringify({",
        "title:r.title||null,authors:r.authors||[],",
        "publishedAt:r.publishedAt||null,isArticle:!!r.isArticle,",
        "body:(r.bodyText||'').trim()})}).catch(e=>{__err=String(e&&e.message||e)});"
    );
    let code_str = v8::String::new(scope, code).ok_or("code too large")?;
    let script = v8::Script::compile(scope, code_str, None).ok_or("compile failed")?;
    if script.run(scope).is_none() {
        return Err("run failed".into());
    }
    // MicrotasksPolicy::Auto：script.run 返回时 promise 回调已执行
    let out_key = v8::String::new(scope, "__out").unwrap();
    if let Some(v) = global.get(scope, out_key.into()) {
        if v.is_string() {
            return Ok(v.to_rust_string_lossy(scope));
        }
    }
    let err_key = v8::String::new(scope, "__err").unwrap();
    if let Some(v) = global.get(scope, err_key.into()) {
        if v.is_string() {
            return Err(v.to_rust_string_lossy(scope));
        }
    }
    Err("extract promise did not settle".into())
}

pub fn head_extract(url: &str) -> (Extract, i32) {
    let t0 = Instant::now();
    let empty = |error: String| Extract {
        title: None,
        authors: vec![],
        published_at: None,
        is_article: false,
        body: String::new(),
        ms: 0,
        wall_ms: t0.elapsed().as_millis(),
        error: Some(error),
    };
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_global(Some(Duration::from_secs(20)))
        .max_redirects(10)
        .build()
        .into();
    let mut resp = match agent
        .get(url)
        .header("user-agent", "Mozilla/5.0 (compatible; webxtract-local/1.0)")
        .call()
    {
        Ok(r) => r,
        Err(ureq::Error::StatusCode(code)) => return (empty(format!("HTTP {code}")), 1),
        Err(e) => return (empty(e.to_string().chars().take(500).collect()), 1),
    };
    let html = match resp.body_mut().read_to_string() {
        Ok(h) => h,
        Err(e) => return (empty(e.to_string().chars().take(500).collect()), 1),
    };
    let te = Instant::now();
    let json = match run_extract_js(&html, url) {
        Ok(j) => j,
        Err(e) => return (empty(e.chars().take(500).collect()), 1),
    };
    let v: serde_json::Value = serde_json::from_str(&json).unwrap_or(serde_json::Value::Null);
    let body = v["body"].as_str().unwrap_or("").to_string();
    let body_chars = body.chars().count();
    let ex = Extract {
        title: v["title"].as_str().map(|s| s.to_string()),
        authors: v["authors"]
            .as_array()
            .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
            .unwrap_or_default(),
        published_at: v["publishedAt"].as_str().map(|s| s.to_string()),
        is_article: v["isArticle"].as_bool().unwrap_or(false),
        body,
        ms: te.elapsed().as_millis(),
        wall_ms: t0.elapsed().as_millis(),
        error: None,
    };
    (ex, if body_chars < 200 { 2 } else { 0 })
}
