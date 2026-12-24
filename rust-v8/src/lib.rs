//! Tiny34K 库入口。桌面二进制和 iOS 静态库共用同一份打分代码。
//! C 接口见 include/tiny34k.h，Swift 侧把头文件加进 bridging header 即可。

pub mod common;
pub mod deai;
#[cfg(feature = "extract")]
pub mod extract;
pub mod firstline;

use common::json_escape;
use std::ffi::{c_char, CStr, CString};

fn text_from(ptr: *const c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned()
}

fn to_c_string(s: String) -> *mut c_char {
    CString::new(s).unwrap_or_default().into_raw()
}

/// 空话检查分数 0-100。text 为 UTF-8 C 字符串。
#[no_mangle]
pub extern "C" fn tiny34k_firstline_score(text: *const c_char) -> f64 {
    firstline::head_firstline(&text_from(text)).score
}

/// 查AI味分数 0-100，越高套话越重。
#[no_mangle]
pub extern "C" fn tiny34k_deai_score(text: *const c_char) -> f64 {
    deai::head_deai(&text_from(text)).score
}

/// 空话检查 JSON：{"score":89.0,"band":"刚好"}。用完调 tiny34k_free_string。
#[no_mangle]
pub extern "C" fn tiny34k_firstline_json(text: *const c_char) -> *mut c_char {
    let r = firstline::head_firstline(&text_from(text));
    to_c_string(format!(
        "{{\"score\":{},\"band\":\"{}\"}}",
        r.score, r.band
    ))
}

/// 查AI味 JSON：分数、档位、命中词组及改法。用完调 tiny34k_free_string。
#[no_mangle]
pub extern "C" fn tiny34k_deai_json(text: *const c_char) -> *mut c_char {
    let r = deai::head_deai(&text_from(text));
    let hits: Vec<String> = r
        .hits
        .iter()
        .chain(r.patterns.iter())
        .map(|h| {
            format!(
                "{{\"text\":{},\"start\":{},\"end\":{},\"grade\":{},\"cat\":{},\"advice\":{}}}",
                json_escape(&h.text),
                h.start,
                h.end,
                h.grade,
                json_escape(&h.cat),
                json_escape(&h.advice)
            )
        })
        .collect();
    to_c_string(format!(
        "{{\"score\":{},\"band\":\"{}\",\"n_chars\":{},\"hits\":[{}]}}",
        r.score,
        r.band,
        r.n_chars,
        hits.join(",")
    ))
}

/// 释放上面两个 JSON 函数返回的字符串。
#[no_mangle]
pub extern "C" fn tiny34k_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        unsafe { drop(CString::from_raw(ptr)) };
    }
}

/// 给 WASM/FFI 调用方分配缓冲区写输入字符串。len 为字节数。
#[no_mangle]
pub extern "C" fn tiny34k_alloc(len: usize) -> *mut u8 {
    let mut buf = Vec::<u8>::with_capacity(len);
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

/// 释放 tiny34k_alloc 分配的缓冲区，len 须与分配时一致。
#[no_mangle]
pub extern "C" fn tiny34k_dealloc(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        unsafe { drop(Vec::from_raw_parts(ptr, 0, len)) };
    }
}
