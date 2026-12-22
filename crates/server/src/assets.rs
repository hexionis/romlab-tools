//! Bütün site açılışta bir kez üretilir, sıkıştırılır ve bellekten sunulur.
//! İstek başına ne şablon çalışır ne diske gidilir.

use crate::pages;
use axum::body::{Body, Bytes};
use axum::extract::Request;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;

struct Entry {
    body: Bytes,
    br: Option<Bytes>,
    kind: &'static str,
    etag: String,
    /// Adresinde özeti olan dosyalar hiç değişmez.
    forever: bool,
}

pub struct Site {
    entries: BTreeMap<String, Entry>,
    not_found: Vec<u8>,
}

/// Dosya adı → özetli adres ("app.js" → "/a/1a2b3c4d/app.js").
pub type Urls = BTreeMap<String, String>;

fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)[..5].iter().map(|b| format!("{b:02x}")).collect()
}

fn brotli(bytes: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    let mut w = brotli::CompressorWriter::new(&mut out, 1 << 16, 9, 22);
    w.write_all(bytes).expect("bellek içi yazım");
    drop(w);
    out
}

fn kind(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or("") {
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "wasm" => "application/wasm",
        "svg" => "image/svg+xml",
        "woff2" => "font/woff2",
        "json" => "application/json",
        "webmanifest" => "application/manifest+json",
        "xml" => "application/xml",
        "txt" => "text/plain; charset=utf-8",
        _ => "text/html; charset=utf-8",
    }
}

impl Site {
    fn put(&mut self, path: &str, body: Vec<u8>, br: Option<Vec<u8>>, kind: &'static str) {
        let br = if kind == "font/woff2" { None } else { Some(br.unwrap_or_else(|| brotli(&body))) };
        self.entries.insert(
            path.into(),
            Entry {
                etag: format!("\"{}\"", hash(&body)),
                body: body.into(),
                br: br.map(Bytes::from),
                kind,
                forever: path.starts_with("/a/"),
            },
        );
    }

    pub fn build(dist: &Path, origin: &str) -> Site {
        let mut site = Site { entries: BTreeMap::new(), not_found: vec![] };
        let mut urls = Urls::new();
        let read = |name: &str| {
            std::fs::read(dist.join(name))
                .unwrap_or_else(|e| panic!("{}/{name}: {e}. Önce `cargo web` çalıştır.", dist.display()))
        };
        let mut add = |site: &mut Site, name: &str, body: Vec<u8>, br: Option<Vec<u8>>| {
            let base = name.rsplit('/').next().unwrap_or(name);
            let url = format!("/a/{}/{base}", hash(&body));
            site.put(&url, body, br, kind(name));
            urls.insert(base.into(), url);
        };

        for f in ["fonts/bricolage.woff2", "fonts/bricolage-tr.woff2", "app.js", "worker.js"] {
            add(&mut site, f, read(f), None);
        }
        for pack in ["detect", "data", "text", "regex", "encode", "hardware", "ops", "design"] {
            let name = format!("{pack}.wasm");
            add(&mut site, &name, read(&name), Some(read(&format!("{name}.br"))));
        }
        for lang in pages::LANGS {
            add(&mut site, &format!("catalog-{}.json", lang.code()), pages::catalog(lang).into(), None);
        }
        // CSS, yazı tiplerinin özetli adreslerini içerir.
        let mut css = String::from_utf8(read("app.css")).expect("app.css UTF-8");
        for f in ["bricolage.woff2", "bricolage-tr.woff2"] {
            css = css.replace(&format!("\"{f}\""), &format!("\"{}\"", url_of(&site, f)));
        }
        add(&mut site, "app.css", css.into(), None);

        let mut routes = vec![];
        for (path, html) in pages::all(&urls, origin) {
            routes.push(path.clone());
            site.put(&path, html.into(), None, "text/html; charset=utf-8");
        }
        site.not_found = pages::not_found(&urls).into();

        let icon = read("favicon.svg");
        site.put("/favicon.svg", icon, None, "image/svg+xml");
        let sitemap: String = routes.iter().map(|r| format!("<url><loc>{origin}{r}</loc></url>")).collect();
        for (path, body) in [
            ("/robots.txt", format!("User-agent: *\nAllow: /\nSitemap: {origin}/sitemap.xml\n")),
            (
                "/sitemap.xml",
                format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?><urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">{sitemap}</urlset>"
                ),
            ),
            ("/llms.txt", pages::llms(origin)),
            ("/manifest.webmanifest", read_text(&read("manifest.webmanifest"))),
        ] {
            site.put(path, body.into(), None, kind(path));
        }

        // Servis işçisi: içerik değişince sürümü de değişir.
        let all: String = site.entries.values().map(|e| e.etag.as_str()).collect();
        let core = ["app.css", "app.js", "worker.js", "detect.wasm", "bricolage.woff2", "bricolage-tr.woff2"];
        let sw = read_text(&read("sw.js"))
            .replace("__VERSION__", &hash(all.as_bytes()))
            .replace("__CORE__", &serde_json::to_string(&core.map(|f| &urls[f])).expect("JSON"))
            .replace(
                "__ALL__",
                &serde_json::to_string(&routes.iter().chain(urls.values()).collect::<Vec<_>>())
                    .expect("JSON"),
            );
        site.put("/sw.js", sw.into(), None, kind("sw.js"));
        site
    }
}

fn url_of<'a>(site: &'a Site, name: &str) -> &'a str {
    let end = format!("/{name}");
    site.entries.keys().find(|k| k.ends_with(&end)).expect("eklenmiş dosya")
}

fn read_text(b: &[u8]) -> String {
    String::from_utf8(b.into()).expect("UTF-8 dosya")
}

pub async fn serve(site: Arc<Site>, req: Request) -> Response {
    if !matches!(*req.method(), Method::GET | Method::HEAD) {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    let path = req.uri().path();
    let Some(e) = site.entries.get(path) else {
        let short = path.trim_end_matches('/');
        // Yalnızca bildiğimiz bir adrese yönlendirilir (açık yönlendirme olmaz).
        if !short.is_empty() && site.entries.contains_key(short) {
            return axum::response::Redirect::permanent(short).into_response();
        }
        let head = [(header::CONTENT_TYPE, "text/html; charset=utf-8"), (header::CACHE_CONTROL, "no-cache")];
        return (StatusCode::NOT_FOUND, head, site.not_found.clone()).into_response();
    };
    let has = |name, want: &str| {
        req.headers().get(name).and_then(|v| v.to_str().ok()).is_some_and(|v| v.contains(want))
    };
    let cache = if e.forever { "public, max-age=31536000, immutable" } else { "no-cache" };
    let mut res = Response::builder()
        .header(header::CONTENT_TYPE, e.kind)
        .header(header::CACHE_CONTROL, cache)
        .header(header::ETAG, &e.etag)
        .header(header::VARY, "Accept-Encoding");
    if has(header::IF_NONE_MATCH, &e.etag) {
        return res.status(StatusCode::NOT_MODIFIED).body(Body::empty()).expect("geçerli yanıt");
    }
    let body = match &e.br {
        Some(br) if has(header::ACCEPT_ENCODING, "br") => {
            res = res.header(header::CONTENT_ENCODING, "br");
            br.clone()
        }
        _ => e.body.clone(),
    };
    res.body(Body::from(body)).expect("geçerli yanıt")
}

pub async fn security_headers(mut res: Response) -> Response {
    let h = res.headers_mut();
    for (k, v) in [
        (
            header::CONTENT_SECURITY_POLICY,
            "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self' data: blob:; font-src 'self'; connect-src 'self'; worker-src 'self'; manifest-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
        ),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "strict-origin-when-cross-origin"),
        (header::STRICT_TRANSPORT_SECURITY, "max-age=31536000"),
    ] {
        h.insert(k, HeaderValue::from_static(v));
    }
    res
}
