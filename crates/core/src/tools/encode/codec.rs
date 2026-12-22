use crate::*;
use base64::Engine;
use base64::prelude::*;

pub const TOOL: Tool = Tool {
    id: "codec",
    pack: "encode",
    category: Category::Encode,
    name: t("Base64, Hex ve URL kodlayıcı", "Base64, hex and URL codec"),
    summary: t("Metni kodlar ya da geri çözer.", "Encode text or decode it back."),
    keywords: "base64 base64url hex url percent encode decode kodla çöz uri html escape",
    input: Some(Input { label: t("Metin", "Text"), example: t("Merhaba dünya!", "Hello, world!") }),
    params: &[
        Param::select(
            "mode",
            t("İşlem", "Direction"),
            &[("encode", t("Kodla", "Encode")), ("decode", t("Çöz", "Decode"))],
            "encode",
        ),
        Param::select(
            "format",
            t("Biçim", "Format"),
            &[
                ("base64", same("Base64")),
                ("base64url", same("Base64 URL")),
                ("hex", same("Hex")),
                ("url", same("URL")),
                ("html", same("HTML")),
            ],
            "base64",
        ),
    ],
    run,
};

fn run(c: &Ctx) -> Res {
    let s = c.input;
    if c.get("mode") == "encode" {
        return Ok(Output::text(match c.get("format") {
            "base64" => BASE64_STANDARD.encode(s),
            "base64url" => BASE64_URL_SAFE_NO_PAD.encode(s),
            "hex" => util::hex(s.as_bytes()),
            "url" => s.bytes().fold(String::new(), |mut o, b| {
                if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                    o.push(b as char);
                } else {
                    o.push_str(&format!("%{b:02X}"));
                }
                o
            }),
            _ => s
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('"', "&quot;")
                .replace('\'', "&#39;"),
        }));
    }
    let bad = |f: &str| format!("{}: {f}", c.t("Geçerli değil", "Not valid"));
    let bytes = match c.get("format") {
        "hex" => util::unhex(s.trim().trim_start_matches("0x")).ok_or(bad("hex"))?,
        "url" => unpercent(s),
        "html" => return Ok(Output::text(unhtml(s))),
        _ => util::unbase64(s).ok_or(bad("Base64"))?,
    };
    match String::from_utf8(bytes) {
        Ok(text) => Ok(Output::text(text)),
        Err(e) => {
            let bytes = e.into_bytes();
            let note = format!(
                "{} ({} {})",
                c.t(
                    "Sonuç metin değil, ikili veri; hex olarak gösteriliyor",
                    "The result is binary, shown as hex"
                ),
                bytes.len(),
                c.t("bayt", "bytes")
            );
            Ok(Output::text(util::hex(&bytes)).block(Block::Notes {
                title: String::new(),
                items: vec![Note { level: "info", line: None, text: note }],
            }))
        }
    }
}

fn unpercent(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let code = (b[i] == b'%').then(|| b.get(i + 1..i + 3)).flatten();
        match code.and_then(|h| util::unhex(std::str::from_utf8(h).ok()?)) {
            Some(v) if v.len() == 1 => {
                out.push(v[0]);
                i += 3;
            }
            _ => {
                out.push(if b[i] == b'+' { b' ' } else { b[i] });
                i += 1;
            }
        }
    }
    out
}

fn unhtml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.bytes().take(12).position(|b| b == b';');
        let ch = end.and_then(|e| {
            let name = &rest[1..e];
            match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some('\u{a0}'),
                _ => {
                    let n = name.strip_prefix('#')?;
                    let code = match n.strip_prefix(['x', 'X']) {
                        Some(h) => u32::from_str_radix(h, 16).ok()?,
                        None => n.parse().ok()?,
                    };
                    char::from_u32(code)
                }
            }
        });
        match (ch, end) {
            (Some(ch), Some(e)) => {
                out.push(ch);
                rest = &rest[e + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let s = "Şu <b>\"ı\"</b> & 100% + ünlü 🦀";
        for f in ["base64", "base64url", "hex", "url", "html"] {
            let go = |s: &str, m: &str| {
                TOOL.run(s, &[("mode".into(), m.into()), ("format".into(), f.into())].into(), &Env::default())
                    .unwrap()
                    .text
            };
            assert_eq!(go(&go(s, "encode"), "decode"), s, "{f}");
            // Bozuk girdi çökmemeli.
            for bad in ["%", "%ü", "&#", "&ü;", "&;", "%4", "abc"] {
                let _ = TOOL.run(
                    bad,
                    &[("mode".into(), "decode".into()), ("format".into(), f.into())].into(),
                    &Env::default(),
                );
            }
        }
    }
}
