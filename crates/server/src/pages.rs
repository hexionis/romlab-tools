//! Sayfaların HTML'i. Form, araç tanımından üretilir; araca özel sayfa yoktur.

use crate::assets::Urls;
use maud::{DOCTYPE, Html, html};
use romlab_core::{Category, Kind, Lang, Param, T, Tool, same, t, tools};
use serde_json::{Value, json};

pub const LANGS: [Lang; 2] = [Lang::Tr, Lang::En];

/// Türkçe kökte, İngilizce `/en` altında.
fn url(lang: Lang, path: &str) -> String {
    match (lang, path) {
        (Lang::Tr, p) => p.into(),
        (Lang::En, "/") => "/en".into(),
        (Lang::En, p) => format!("/en{p}"),
    }
}

/// Tarayıcı tarafının kullandığı metinler.
const UI: &[(&str, T)] = &[
    ("copy", t("Kopyala", "Copy")),
    ("copied", t("Kopyalandı", "Copied")),
    ("save", t("İndir", "Download")),
    ("working", t("Çalışıyor…", "Working…")),
    (
        "timeout",
        t(
            "Bu girdi çok uzun sürdü, durduruldu. Daha küçük bir parçayla dene.",
            "This took too long and was stopped. Try a smaller piece.",
        ),
    ),
    (
        "crash",
        t(
            "Araç beklenmedik biçimde durdu. Sayfayı yenileyip tekrar dene.",
            "The tool stopped unexpectedly. Reload and try again.",
        ),
    ),
    (
        "offline",
        t("Araç indirilemedi. Bağlantını denetle.", "Could not load the tool. Check your connection."),
    ),
    ("empty", t("Sonuç burada görünecek.", "The result will appear here.")),
    ("nothing", t("Sonuç boş.", "The result is empty.")),
    ("open", t("Aracı aç", "Open tool")),
    ("looks", t("Bu şuna benziyor:", "This looks like:")),
    ("also", t("Şunlar da olur:", "Or try:")),
    ("found", t("Eşleşen araçlar:", "Matching tools:")),
    ("none", t("Buna uyan araç yok. Başka bir kelime dene.", "No matching tool. Try another word.")),
    ("then", t("Sonucu şuna aktar", "Send result to")),
    ("pick", t("Araç seç…", "Pick a tool…")),
    ("remove", t("Kaldır", "Remove")),
    ("up", t("Yukarı al", "Move up")),
    ("down", t("Aşağı al", "Move down")),
    ("linked", t("Bağlantı kopyalandı", "Link copied")),
    ("saving", t("İndiriliyor…", "Downloading…")),
    ("saved", t("Hazır: site artık internetsiz de açılır.", "Done: the site now works offline.")),
    (
        "save_failed",
        t("Olmadı. Bağlantını denetleyip tekrar dene.", "That failed. Check your connection and try again."),
    ),
    ("bits", t("Bitler: çevirmek için tıkla", "Bits: click to flip")),
    ("line", t("satır", "line")),
    ("drop", t("Dosya 1 MB'tan büyük.", "The file is larger than 1 MB.")),
];

struct Page<'a> {
    lang: Lang,
    path: &'a str,
    title: String,
    about: &'a str,
    urls: &'a Urls,
    /// Tarayıcı tarafına giden sayfa verisi.
    data: Value,
}

fn layout(p: Page, origin: &str, body: Html) -> String {
    let l = p.lang;
    let other = if l == Lang::Tr { Lang::En } else { Lang::Tr };
    let packs: Value = p
        .urls
        .iter()
        .filter_map(|(k, v)| Some((k.strip_suffix(".wasm")?.to_string(), v.clone().into())))
        .collect::<serde_json::Map<_, _>>()
        .into();
    let mut data = json!({
        "lang": l.code(),
        "base": if l == Lang::En { "/en" } else { "" },
        "packs": packs,
        "worker": p.urls["worker.js"],
        "catalog": p.urls[&format!("catalog-{}.json", l.code())],
        "t": UI.iter().map(|(k, v)| (k.to_string(), v.get(l).into())).collect::<serde_json::Map<_, _>>(),
    });
    for (k, v) in p.data.as_object().into_iter().flatten() {
        data[k] = v.clone();
    }
    // `</script>` ile betikten kaçılamasın.
    let data = data.to_string().replace('<', "\\u003c");
    let known = !p.path.is_empty();
    let nav = [("/zincir", t("Zincir", "Chain")), ("/ajanlar", t("API ve ajanlar", "API & agents"))];
    html! {
        (DOCTYPE)
        html lang=(l.code()) {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { (p.title) }
                meta name="description" content=(p.about);
                meta name="color-scheme" content="light dark";
                link rel="icon" href="/favicon.svg" type="image/svg+xml";
                link rel="manifest" href="/manifest.webmanifest";
                link rel="preload" href=(p.urls["bricolage.woff2"]) as="font" type="font/woff2" crossorigin;
                link rel="stylesheet" href=(p.urls["app.css"]);
                script type="application/json" id="page" { (Html::from_already_escaped(data)) }
                script type="module" src=(p.urls["app.js"]) {}
                @if known {
                    link rel="canonical" href=(format!("{origin}{}", url(l, p.path)));
                    @for x in LANGS {
                        link rel="alternate" hreflang=(x.code()) href=(format!("{origin}{}", url(x, p.path)));
                    }
                    meta property="og:title" content=(p.title);
                    meta property="og:description" content=(p.about);
                    meta property="og:type" content="website";
                } @else {
                    meta name="robots" content="noindex";
                }
            }
            body {
                a.skip href="#main" { (t("İçeriğe geç", "Skip to content").get(l)) }
                header.top {
                    a.brand href=(url(l, "/")) { "romlab" span { "tools" } }
                    nav aria-label=(t("Ana menü", "Main menu").get(l)) {
                        @for (href, name) in nav {
                            a href=(url(l, href)) aria-current=[(p.path == href).then_some("page")] { (name.get(l)) }
                        }
                        a href=(url(other, if known { p.path } else { "/" })) hreflang=(other.code()) lang=(other.code()) {
                            (if other == Lang::En { "English" } else { "Türkçe" })
                        }
                        button #flip type="button" { (t("Matı çevir", "Flip the mat").get(l)) }
                    }
                }
                // Cloudflare, örneklerdeki e-posta adreslerini gizleyip bozmasın.
                (Html::from_already_escaped("<!--email_off-->".into()))
                main #main { (body) }
                (Html::from_already_escaped("<!--/email_off-->".into()))
                footer.foot {
                    p {
                        (t("Araçlar tarayıcında çalışır; yazdıkların cihazından çıkmaz.", "Tools run in your browser; what you type never leaves your device.").get(l))
                    }
                    p {
                        button #offline type="button" { (t("İnternetsiz kullanıma indir", "Save for offline use").get(l)) }
                        a href="https://github.com/hexionis/romlab-tools" { (t("Kaynak kodu", "Source code").get(l)) }
                        a href="https://romlab.dev" { "romlab.dev" }
                    }
                }
                p #toast role="status" aria-live="polite" {}
                noscript { p.noscript { (t("Araçlar için JavaScript gerekir. API ve komut satırı JavaScript'siz çalışır.", "The tools need JavaScript. The API and CLI work without it.").get(l)) } }
            }
        }
    }
    .into_string()
}

fn home(l: Lang, urls: &Urls, origin: &str) -> String {
    let tries = [
        ("JWT", romlab_core::find("jwt").and_then(|t| t.input).map_or("", |i| i.example.get(l))),
        ("Cron", "*/15 9-18 * * 1-5"),
        ("JSON", r#"{"ad":"Ada","diller":["rust","c"],"aktif":true}"#),
        (t("Renk", "Color").get(l), "#f07a58"),
        (t("Direnç", "Resistor").get(l), "4k7"),
        ("Hex", "0x4048F5C3"),
    ];
    let body = html! {
        section.hero {
            h1 { (t("Yapıştır gitsin.", "Just paste it.").get(l)) }
            div.sheet.smart {
                label for="box" {
                    (t("Elindekini buraya yapıştır ya da ne aradığını yaz", "Paste anything here, or type what you need").get(l))
                }
                textarea #box rows="3" spellcheck="false" autocomplete="off" autocapitalize="off" {}
                div.tries {
                    span { (t("Dene:", "Try:").get(l)) }
                    @for (name, value) in tries {
                        button type="button" data-try=(value) { (name) }
                    }
                }
                div #found aria-live="polite" {}
            }
        }
        section.index aria-labelledby="all" {
            h2 #all { (t("Bütün araçlar", "All tools").get(l)) }
            div.shelves {
                @for cat in Category::ALL {
                    section.shelf data-cat=(cat.id()) {
                        h3 { (cat.name().get(l)) }
                        ul {
                            @for tool in tools().iter().filter(|t| t.category == cat) {
                                li {
                                    a href=(url(l, &format!("/t/{}", tool.id))) {
                                        strong { (tool.name.get(l)) }
                                        span { (tool.summary.get(l)) }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    };
    layout(
        Page {
            lang: l,
            path: "/",
            title: t("Romlab Tools — geliştirici araçları", "Romlab Tools — developer tools").get(l).into(),
            about: t(
                "Yapıştırdığını tanıyan geliştirici araçları: çeviriciler, regex, donanım, DevOps, AI. Tarayıcında çalışır, internetsiz de açılır.",
                "Developer tools that recognise what you paste: converters, regex, hardware, DevOps, AI. Runs in your browser, even offline.",
            )
            .get(l),
            urls,
            data: json!({"page": "home"}),
        },
        origin,
        body,
    )
}

fn field(p: &Param, l: Lang) -> Html {
    let id = format!("p-{}", p.id);
    html! {
        @match p.kind {
            Kind::Select(options) if options.len() <= 6 => fieldset.seg {
                legend { (p.label.get(l)) }
                div {
                    @for (value, name) in options {
                        label {
                            input type="radio" name=(p.id) value=(value) checked[*value == p.default];
                            span { (name.get(l)) }
                        }
                    }
                }
            },
            Kind::Select(options) => div.field {
                label for=(id) { (p.label.get(l)) }
                select id=(id) name=(p.id) {
                    @for (value, name) in options {
                        option value=(value) selected[*value == p.default] { (name.get(l)) }
                    }
                }
            },
            Kind::Number { min, max } => div.field.short {
                label for=(id) { (p.label.get(l)) }
                input id=(id) name=(p.id) type="number" min=(min) max=(max) value=(p.default);
            },
            // Uzun değer bekleyen ayar (ör. regex deseni) bütün satırı alır.
            Kind::Text => div.field.wide[p.default.len() > 24] {
                label for=(id) { (p.label.get(l)) }
                input id=(id) name=(p.id) type="text" value=(p.default) spellcheck="false" autocomplete="off" autocapitalize="off";
            },
            Kind::Flag => label.check {
                input type="checkbox" name=(p.id) checked[p.default == "true"];
                span { (p.label.get(l)) }
            },
            Kind::LongText => {}
        }
    }
}

fn area(id: &str, name: &str, label: &str, value: &str) -> Html {
    html! {
        div.area {
            label for=(id) { (label) }
            // Baştaki satır sonu: tarayıcı textarea'nın ilk satır sonunu yutar.
            textarea id=(id) name=(name) spellcheck="false" autocomplete="off" autocapitalize="off" { "\n" (value) }
        }
    }
}

/// Aracın diğer yüzeylerden nasıl çağrılacağı.
fn elsewhere(tool: &Tool, l: Lang, origin: &str) -> Html {
    let shown: Vec<_> = tool
        .params
        .iter()
        .filter(|p| !matches!(p.kind, Kind::LongText) && !p.default.is_empty())
        .take(2)
        .collect();
    let quote = |v: &str| {
        if v.contains(|c: char| !c.is_ascii_alphanumeric() && !"._-+:#".contains(c)) {
            format!("'{v}'")
        } else {
            v.into()
        }
    };
    let cli_args: String = shown.iter().map(|p| format!(" {}={}", p.id, quote(p.default))).collect();
    let params: serde_json::Map<String, Value> =
        shown.iter().map(|p| (p.id.into(), p.default.into())).collect();
    let mut body = serde_json::Map::new();
    if tool.input.is_some() {
        body.insert("input".into(), "…".into());
    }
    if !params.is_empty() {
        body.insert("params".into(), params.into());
    }
    let body = Value::Object(body).to_string().replace('\'', "'\\''");
    let pipe = if tool.input.is_some() { t("cat dosya | ", "cat file | ").get(l) } else { "" };
    html! {
        details.sheet.elsewhere {
            summary { (t("Bu aracı kodundan, terminalden ya da AI ajanından kullan", "Use this from code, the terminal or an AI agent").get(l)) }
            dl {
                dt { "API" }
                dd { pre { "curl " (origin) "/api/v1/tools/" (tool.id) " \\\n  --json '" (body) "'" } }
                dt { (t("Terminal", "Terminal").get(l)) }
                dd { pre { (pipe) "romlab " (tool.id) (cli_args) } }
                dt { "MCP" }
                dd { pre { "run_tool  tool=\"" (tool.id) "\"" } }
            }
            p { a href=(url(l, "/ajanlar")) { (t("Kurulum ve ayrıntılar", "Setup and details").get(l)) } }
        }
    }
}

fn tool_page(tool: &Tool, l: Lang, urls: &Urls, origin: &str) -> String {
    let path = format!("/t/{}", tool.id);
    let settings = tool.params.iter().filter(|p| !matches!(p.kind, Kind::LongText)).collect::<Vec<_>>();
    // Tek satırlık şeyler (renk, IP, sayı) isteyen araçta kutu küçük başlar.
    let short = tool.input.is_some_and(|i| {
        i.example.en.len() < 48 && !i.example.en.contains('\n') && !["hash", "codec"].contains(&tool.id)
    });
    let body = html! {
        div.toolhead data-cat=(tool.category.id()) {
            p.crumb { a href=(url(l, "/")) { (t("Bütün araçlar", "All tools").get(l)) } " / " (tool.category.name().get(l)) }
            h1 { (tool.name.get(l)) }
            p { (tool.summary.get(l)) }
        }
        div.bench {
            form #form.sheet.short[short] {
                @if !settings.is_empty() {
                    div.settings { @for p in settings { (field(p, l)) } }
                }
                @if let Some(i) = tool.input {
                    (area("input", "input", i.label.get(l), i.example.get(l)))
                }
                @for p in tool.params.iter().filter(|p| matches!(p.kind, Kind::LongText)) {
                    (area(&format!("p-{}", p.id), p.id, p.label.get(l), p.default))
                }
                div.actions {
                    @if tool.input.is_some() {
                        button #clear type="button" { (t("Temizle", "Clear").get(l)) }
                        @if !short {
                            button #pick type="button" { (t("Dosya aç", "Open file").get(l)) }
                            input #file type="file" hidden;
                        }
                    }
                    @if ["uuid", "password"].contains(&tool.id) { button.main #again type="button" { (t("Yeniden üret", "Generate again").get(l)) } }
                    button #share type="button" { (t("Bağlantıyı kopyala", "Copy link").get(l)) }
                }
            }
            section.sheet.result aria-label=(t("Sonuç", "Result").get(l)) aria-live="polite" {
                div #out {}
                div #next.next hidden {}
            }
        }
        (elsewhere(tool, l, origin))
    };
    layout(
        Page {
            lang: l,
            path: &path,
            title: format!("{} — Romlab Tools", tool.name.get(l)),
            about: tool.summary.get(l),
            urls,
            data: json!({"page": "tool", "tool": tool.id, "pack": tool.pack}),
        },
        origin,
        body,
    )
}

fn chain_page(l: Lang, urls: &Urls, origin: &str) -> String {
    let body = html! {
        div.toolhead {
            h1 { (t("Araç zinciri", "Tool chain").get(l)) }
            p { (t("Bir aracın sonucu sıradakinin girdisi olur. Kurduğun zinciri bağlantıyla paylaşabilirsin.", "Each tool's result becomes the next one's input. Share the whole chain with a link.").get(l)) }
        }
        div.chain {
            div.sheet { (area("input", "input", t("Başlangıç", "Start with").get(l), "")) }
            ol #steps {}
            div.sheet.append {
                label for="add" { (t("Sıradaki araç", "Next tool").get(l)) }
                select #add {}
                button #share type="button" { (t("Bağlantıyı kopyala", "Copy link").get(l)) }
            }
            div.sheet.expr {
                p { (t("Aynı zincir terminalde:", "The same chain in a terminal:").get(l)) }
                pre #expr {}
            }
        }
    };
    layout(
        Page {
            lang: l,
            path: "/zincir",
            title: t("Araç zinciri — Romlab Tools", "Tool chain — Romlab Tools").get(l).into(),
            about: t(
                "Geliştirici araçlarını birbirine bağla, tek seferde çalıştır, bağlantıyla paylaş.",
                "Connect developer tools, run them in one go, share with a link.",
            )
            .get(l),
            urls,
            data: json!({"page": "chain"}),
        },
        origin,
        body,
    )
}

fn agents_page(l: Lang, urls: &Urls, origin: &str) -> String {
    let block = |title: T, text: T, code: String| {
        html! { section { h2 { (title.get(l)) } p { (text.get(l)) } pre { (code) } } }
    };
    let body = html! {
        div.toolhead {
            h1 { (t("API ve ajanlar", "API & agents").get(l)) }
            p { (t("Sitedeki her araç dışarıdan da çalışır. Anahtar ya da üyelik gerekmez; sınır dakikada 120 istek.", "Every tool here also works from outside. No key, no sign-up; the limit is 120 requests per minute.").get(l)) }
        }
        div.sheet.doc {
            (block(
                same("Claude Code"),
                t("Bu komut araçları ajanına ekler. Ajan kendisi arar, çalıştırır, birbirine bağlar.", "This adds the tools to your agent, which can then search, run and chain them."),
                format!("claude mcp add --transport http romlab {origin}/mcp"),
            ))
            (block(
                t("Diğer MCP istemcileri", "Other MCP clients"),
                t("Uzak MCP sunucusu olarak şu adresi ver:", "Add this address as a remote MCP server:"),
                format!("{origin}/mcp"),
            ))
            (block(
                same("API"),
                t("Dosyayı doğrudan gönder, düz metin al. Ayarlar adrese yazılır:", "Send a file, get plain text back. Parameters go in the URL:"),
                format!("curl --data-binary @config.yaml -H 'content-type: text/plain' \\\n  '{origin}/api/v1/tools/convert?to=toml'"),
            ))
            (block(
                t("API'de zincir", "Chains over the API"),
                t("Birden çok aracı tek istekte çalıştır; yanıt JSON olur:", "Run several tools in one request; the reply is JSON:"),
                format!("curl {origin}/api/v1/chain \\\n  --json '{{\"chain\": \"codec mode=decode | json\", \"input\": \"eyJhIjoxfQ==\"}}'"),
            ))
            (block(
                t("Komut satırı", "Command line"),
                t("İnternetsiz çalışır. Kurmak için Rust gerekir:", "Works offline. Installing needs Rust:"),
                "cargo install --git https://github.com/hexionis/romlab-tools romlab-cli\nromlab list".into(),
            ))
            section {
                h2 { (t("Makineler için", "For machines").get(l)) }
                ul {
                    li { a href="/openapi.json" { "OpenAPI" } }
                    li { a href="/api/v1/tools" { (t("Araç listesi (JSON)", "Tool list (JSON)").get(l)) } }
                    li { a href="/llms.txt" { "llms.txt" } }
                }
            }
        }
    };
    layout(
        Page {
            lang: l,
            path: "/ajanlar",
            title: t("API ve ajanlar — Romlab Tools", "API & agents — Romlab Tools").get(l).into(),
            about: t(
                "Romlab araçlarını API, MCP ve komut satırından kullan.",
                "Use Romlab tools over the API, MCP and the command line.",
            )
            .get(l),
            urls,
            data: json!({"page": "doc"}),
        },
        origin,
        body,
    )
}

pub fn not_found(urls: &Urls) -> String {
    let body = html! {
        div.toolhead {
            h1 { "404" }
            p { "Bu sayfa matın üstünde yok. " span lang="en" { "Nothing on the mat here." } }
            p { a href="/" { "Bütün araçlar" } " · " a href="/en" lang="en" { "All tools" } }
        }
    };
    let page = Page {
        lang: Lang::Tr,
        path: "",
        title: "404 — Romlab Tools".into(),
        about: "",
        urls,
        data: json!({"page": "doc"}),
    };
    layout(page, "", body)
}

pub fn all(urls: &Urls, origin: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    for l in LANGS {
        out.push((url(l, "/"), home(l, urls, origin)));
        out.push((url(l, "/zincir"), chain_page(l, urls, origin)));
        out.push((url(l, "/ajanlar"), agents_page(l, urls, origin)));
        for tool in tools() {
            out.push((url(l, &format!("/t/{}", tool.id)), tool_page(tool, l, urls, origin)));
        }
    }
    out
}

/// Arama, "sonucu aktar" ve zincir için araç listesi. Ayarların formu da
/// burada hazır gelir; tarayıcı tarafı ayar türlerini bilmek zorunda kalmaz.
pub fn catalog(l: Lang) -> String {
    tools()
        .iter()
        .map(|t| {
            let form: String = t
                .params
                .iter()
                .map(|p| match p.kind {
                    Kind::LongText => {
                        area(&format!("p-{}", p.id), p.id, p.label.get(l), p.default).into_string()
                    }
                    _ => field(p, l).into_string(),
                })
                .collect();
            json!({
                "id": t.id,
                "pack": t.pack,
                "name": t.name.get(l),
                "category": t.category.name().get(l),
                "input": t.input.is_some(),
                "words": format!("{} {} {} {}", t.id, t.name.tr, t.name.en, t.keywords).to_lowercase(),
                "form": form,
            })
        })
        .collect::<Value>()
        .to_string()
}

pub fn llms(origin: &str) -> String {
    let list: String = tools()
        .iter()
        .map(|t| format!("- [{}]({origin}/en/t/{}): {}\n", t.name.en, t.id, t.summary.en))
        .collect();
    format!(
        "# Romlab Tools\n\n> Deterministic developer tools, usable from the web, HTTP API, CLI and MCP. No key needed.\n\n\
         - MCP (streamable HTTP): {origin}/mcp\n- OpenAPI: {origin}/openapi.json\n\
         - Run a tool: POST {origin}/api/v1/tools/{{id}} with JSON {{\"input\": \"...\", \"params\": {{}}}}\n\
         - Run a chain: POST {origin}/api/v1/chain with {{\"chain\": \"codec mode=decode | json\", \"input\": \"...\"}}\n\n\
         ## Tools\n\n{list}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn urls() -> Urls {
        let mut files: Vec<String> =
            ["app.css", "app.js", "worker.js", "bricolage.woff2", "detect.wasm"].map(String::from).into();
        files.extend(tools().iter().map(|t| format!("{}.wasm", t.pack)));
        files.extend(LANGS.map(|l| format!("catalog-{}.json", l.code())));
        files.into_iter().map(|f| (f.clone(), format!("/a/x/{f}"))).collect()
    }

    #[test]
    fn every_page_renders_without_loading_wasm() {
        let pages = all(&urls(), "https://example.test");
        assert_eq!(pages.len(), (tools().len() + 3) * 2);
        for (path, html) in pages {
            assert!(html.contains("<h1>"), "{path}");
            // Paketler yalnızca veri olarak anılır; önden yüklenmez.
            assert!(!html.contains("href=\"/a/x/detect.wasm") && !html.contains(".wasm\" as="), "{path}");
        }
    }
}
