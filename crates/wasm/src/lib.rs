//! Tarayıcı köprüsü. JSON girer, JSON çıkar; wasm-bindgen gerekmez.
//!
//! `alloc(len)` ile yer aç, JSON'u yaz, `call(ptr, len)` çağır. Dönen adreste
//! 4 baytlık (little endian) uzunluk ve ardından yanıt durur; `release` ile bırak.

use romlab_core::{Env, Lang, Params, chain, detect, find};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Request {
    Run {
        tool: String,
        #[serde(default)]
        input: String,
        #[serde(default)]
        params: Params,
        lang: Lang,
        now_ms: i64,
        entropy: Vec<u8>,
    },
    Detect {
        input: String,
        lang: Lang,
    },
    ParseChain {
        expr: String,
        lang: Lang,
    },
}

fn handle(bytes: &[u8]) -> Result<Value, String> {
    let to = |v: Result<Value, _>| v.map_err(|e: serde_json::Error| e.to_string());
    match serde_json::from_slice(bytes).map_err(|e| e.to_string())? {
        Request::Run { tool, input, params, lang, now_ms, entropy } => {
            let tool = find(&tool).ok_or("tool is not in this pack")?;
            to(serde_json::to_value(tool.run(&input, &params, &Env { now_ms, entropy, lang })?))
        }
        Request::Detect { input, lang } => to(serde_json::to_value(detect::detect(&input, lang))),
        Request::ParseChain { expr, lang } => to(serde_json::to_value(chain::parse(&expr, lang)?)),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; len].into_boxed_slice()).cast()
}

/// # Safety
/// `ptr`, `alloc(len)`den dönmüş ve henüz kullanılmamış olmalı.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn call(ptr: *mut u8, len: usize) -> *mut u8 {
    let input = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)) };
    let reply = match handle(&input) {
        Ok(v) => json!({ "ok": v }),
        Err(e) => json!({ "error": e }),
    };
    let mut out = vec![0; 4];
    serde_json::to_writer(&mut out, &reply).expect("bellek içi yazım");
    let n = (out.len() - 4) as u32;
    out[..4].copy_from_slice(&n.to_le_bytes());
    Box::into_raw(out.into_boxed_slice()).cast()
}

/// # Safety
/// `ptr`, `call`dan dönmüş olmalı; `len` yanıtın uzunluğu (baştaki 4 bayt hariç).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn release(ptr: *mut u8, len: usize) {
    drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len + 4)) });
}
