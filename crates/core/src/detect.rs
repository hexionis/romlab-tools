//! Akıllı kutu: yapıştırılan şeyi tanır, uygun araçları önerir.
//!
//! Tarayıcıda her yapıştırmada çalıştığı için kendi minik WASM paketindedir;
//! buraya ağır bağımlılık ekleme.

use crate::{Lang, T, same, t, util};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Suggestion {
    pub tool: &'static str,
    pub params: Vec<(&'static str, String)>,
    /// Girdinin ne olduğu ("JWT", "Unix zamanı"...).
    pub what: &'static str,
}

pub fn detect(input: &str, lang: Lang) -> Vec<Suggestion> {
    let s = input.trim();
    let mut out: Vec<Suggestion> = vec![];
    if s.is_empty() {
        return out;
    }
    let add = |out: &mut Vec<Suggestion>, tool, what: T, params: &[(&'static str, &str)]| {
        out.push(Suggestion {
            tool,
            what: what.get(lang),
            params: params.iter().map(|(k, v)| (*k, v.to_string())).collect(),
        })
    };
    let one_line = !s.contains('\n');
    let digits = s.bytes().all(|b| b.is_ascii_digit());

    if one_line {
        let bare = s.strip_prefix("Bearer ").unwrap_or(s);
        if bare.starts_with("eyJ") && bare.split('.').count() == 3 {
            add(&mut out, "jwt", same("JWT"), &[]);
        }
        if is_uuid(s) {
            add(&mut out, "uuid", same("UUID"), &[]);
        }
        if is_color(s) {
            add(&mut out, "color", t("Renk", "Color"), &[]);
        }
        if digits && matches!(s.len(), 10 | 13) || is_date(s) {
            add(&mut out, "timestamp", t("Zaman", "Timestamp"), &[]);
        }
        if is_address(s) {
            add(&mut out, "subnet", t("Ağ adresi", "Network address"), &[]);
        }
        if is_cron(s) {
            add(&mut out, "cron", t("Cron ifadesi", "Cron expression"), &[]);
        }
        if is_mode(s) {
            add(&mut out, "chmod", t("Dosya izni", "File mode"), &[]);
        }
        if is_number(s) {
            add(&mut out, "number", t("Sayı", "Number"), &[]);
        }
        if !digits && util::si(s).is_some_and(|v| v > 0.0) && s.contains(['k', 'K', 'M', 'R', 'Ω']) {
            add(&mut out, "resistor", t("Direnç", "Resistance"), &[]);
        }
    }

    if s.starts_with(['{', '[']) && serde_json::from_str::<serde::de::IgnoredAny>(s).is_ok() {
        if s.contains("\"scripts\"") || s.contains("\"dependencies\"") {
            add(&mut out, "agents-md", same("package.json"), &[]);
        }
        add(&mut out, "json", same("JSON"), &[]);
        add(&mut out, "types", same("JSON"), &[]);
        add(&mut out, "convert", same("JSON"), &[("from", "json"), ("to", "yaml")]);
        return out;
    }
    if s.starts_with(['{', '[']) && s.len() > 1 && s.contains(['"', ':', ',']) && !is_toml(s) {
        add(&mut out, "json", t("Bozuk JSON", "Broken JSON"), &[]);
    }
    if is_dockerfile(s) {
        add(&mut out, "dockerfile", same("Dockerfile"), &[]);
        return out;
    }
    if is_toml(s) {
        if s.contains("[package]") || s.contains("[workspace]") {
            add(&mut out, "agents-md", same("Cargo.toml"), &[]);
        }
        add(&mut out, "convert", same("TOML"), &[("from", "toml"), ("to", "json")]);
    } else if is_yaml(s) {
        add(&mut out, "convert", same("YAML"), &[("from", "yaml"), ("to", "json")]);
    } else if is_csv(s) {
        add(&mut out, "convert", same("CSV"), &[("from", "csv"), ("to", "json")]);
    }
    if percent_encoded(s) {
        add(
            &mut out,
            "codec",
            t("URL kodlu metin", "URL-encoded text"),
            &[("format", "url"), ("mode", "decode")],
        );
    }
    if out.is_empty() && looks_base64(s) {
        add(&mut out, "codec", same("Base64"), &[("format", "base64"), ("mode", "decode")]);
    }
    if out.is_empty() {
        if one_line && is_identifier(s) {
            add(&mut out, "case", t("İsim", "Identifier"), &[]);
        }
        add(&mut out, "hash", t("Metin", "Text"), &[]);
        add(&mut out, "codec", t("Metin", "Text"), &[("format", "base64"), ("mode", "encode")]);
        if !one_line {
            add(&mut out, "diff", t("Metin", "Text"), &[]);
        }
    }
    out
}

fn is_uuid(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

fn is_color(s: &str) -> bool {
    let l = s.to_ascii_lowercase();
    match l.strip_prefix('#') {
        Some(h) => matches!(h.len(), 3 | 4 | 6 | 8) && h.bytes().all(|b| b.is_ascii_hexdigit()),
        None => ["rgb(", "rgba(", "hsl(", "hsla(", "oklch("].iter().any(|p| l.starts_with(p)),
    }
}

fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 10
        && b[..10].iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            _ => c.is_ascii_digit(),
        })
        && (b.len() == 10 || b[10] == b'T' || b[10] == b' ')
}

fn is_address(s: &str) -> bool {
    let (ip, prefix) = s.split_once('/').unwrap_or((s, "0"));
    ip.parse::<std::net::IpAddr>().is_ok() && prefix.parse::<u8>().is_ok_and(|p| p <= 128)
}

fn is_cron(s: &str) -> bool {
    let f: Vec<_> = s.split_whitespace().collect();
    s.starts_with('@') && ["@daily", "@hourly", "@weekly", "@monthly", "@yearly"].contains(&s)
        || f.len() == 5
            && f.iter().any(|x| x.contains(['*', '/']) || x.bytes().all(|b| b.is_ascii_digit()))
            && f[..2].iter().all(|x| x.bytes().all(|b| b"0123456789*/,-".contains(&b)))
}

fn is_mode(s: &str) -> bool {
    let octal = matches!(s.len(), 3 | 4) && s.bytes().all(|b| (b'0'..=b'7').contains(&b));
    octal || matches!(s.len(), 9 | 10) && s.bytes().all(|b| b"rwxsStT-dl".contains(&b))
}

fn is_number(s: &str) -> bool {
    let l = s.to_ascii_lowercase();
    let n = l.strip_prefix('-').unwrap_or(&l);
    let all = |x: &str, r| !x.is_empty() && x.chars().all(|c| c.is_digit(r) || c == '_');
    n.strip_prefix("0x").is_some_and(|x| all(x, 16))
        || n.strip_prefix("0b").is_some_and(|x| all(x, 2))
        || n.strip_prefix("0o").is_some_and(|x| all(x, 8))
        || all(n, 10) && n.len() <= 20
}

fn is_dockerfile(s: &str) -> bool {
    let mut lines = s.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'));
    let head = lines.next().unwrap_or("").to_ascii_uppercase();
    let next = |l: &str| {
        ["FROM ", "RUN ", "COPY ", "WORKDIR ", "CMD ", "ENTRYPOINT ", "ENV ", "ARG "]
            .iter()
            .any(|k| l.starts_with(k))
    };
    head.starts_with("FROM ") && lines.next().is_none_or(next)
        || head.starts_with("ARG ") && s.contains("\nFROM ")
}

fn is_toml(s: &str) -> bool {
    let lines = || s.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'));
    let table = |l: &str| {
        l.starts_with('[')
            && l.ends_with(']')
            && l.trim_matches(['[', ']']).bytes().all(|b| b.is_ascii_alphanumeric() || b"._-\" ".contains(&b))
            && l.bytes().any(|b| b.is_ascii_alphabetic())
    };
    let pair = |l: &str| {
        l.split_once('=').is_some_and(|(k, v)| {
            let (k, v) = (k.trim(), v.trim());
            !k.is_empty()
                && k.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-\"".contains(&b))
                && v.starts_with(|c: char| c.is_ascii_digit() || "\"'[{tf-".contains(c))
        })
    };
    lines().next().is_some_and(|l| table(l) || pair(l)) && lines().any(pair)
}

fn is_yaml(s: &str) -> bool {
    let key = |l: &str| {
        let l = l.trim_start_matches("- ");
        l.split_once(':').is_some_and(|(k, v)| {
            !k.is_empty()
                && (v.is_empty() || v.starts_with(' '))
                && k.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-/\"' ".contains(&b))
                && k.split(' ').count() <= 2
        })
    };
    let lines: Vec<_> = s.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    lines.len() > 1
        && (lines[0] == "---" || key(lines[0]))
        && lines.iter().filter(|l| key(l) || l.starts_with("- ")).count() * 2 > lines.len()
}

fn is_csv(s: &str) -> bool {
    let mut lines = s.lines().filter(|l| !l.trim().is_empty()).take(10);
    let Some(head) = lines.next() else { return false };
    [',', ';', '\t'].iter().any(|sep| {
        let n = head.matches(*sep).count();
        let mut rest = lines.clone().peekable();
        n > 0 && rest.peek().is_some() && rest.all(|l| l.matches(*sep).count() >= n)
    })
}

fn percent_encoded(s: &str) -> bool {
    let b = s.as_bytes();
    !s.contains(char::is_whitespace)
        && b.windows(3).any(|w| w[0] == b'%' && w[1..].iter().all(u8::is_ascii_hexdigit))
}

fn looks_base64(s: &str) -> bool {
    s.len() >= 8
        && !s.contains(' ')
        && (s.ends_with('=') || s.bytes().any(|b| b.is_ascii_uppercase() || b.is_ascii_digit()))
        && util::unbase64(s).is_some_and(|b| {
            std::str::from_utf8(&b).is_ok_and(|t| !t.chars().any(|c| c.is_control() && !c.is_whitespace()))
        })
}

fn is_identifier(s: &str) -> bool {
    s.len() <= 80
        && s.split_whitespace().count() <= 4
        && s.chars().all(|c| c.is_alphanumeric() || " _-.".contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first(s: &str) -> &'static str {
        detect(s, Lang::En).first().map(|x| x.tool).unwrap_or("")
    }

    #[test]
    fn recognises_common_pastes() {
        for (input, tool) in [
            ("eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.c2ln", "jwt"),
            ("0198c0de-7a11-7c3e-9b1f-2f0c9a4d5e6f", "uuid"),
            ("#f07a58", "color"),
            ("1700000000", "timestamp"),
            ("2026-01-01T10:00:00Z", "timestamp"),
            ("10.0.0.0/8", "subnet"),
            ("*/5 * * * *", "cron"),
            ("755", "chmod"),
            ("0xDEADBEEF", "number"),
            ("4k7", "resistor"),
            ("{\"a\":1}", "json"),
            ("{\"a\":1,}", "json"),
            ("FROM alpine\nRUN ls", "dockerfile"),
            ("[server]\nport = 1", "convert"),
            ("a: 1\nb:\n  - x", "convert"),
            ("ad,yas\nAli,3", "convert"),
            ("merhaba%20d%C3%BCnya", "codec"),
            ("bWVyaGFiYSBkw7xueWE=", "codec"),
            ("kullanici_adi", "case"),
            ("Bugün hava çok güzel, değil mi?", "hash"),
        ] {
            assert_eq!(first(input), tool, "{input}");
        }
        assert!(detect("  ", Lang::En).is_empty());
    }

    #[test]
    fn suggestions_point_to_real_tools() {
        for input in ["{\"scripts\":{}}", "[package]\nname = \"x\"", "a\nb", "755", "4k7", "#fff"] {
            for s in detect(input, Lang::Tr) {
                let tool = crate::find(s.tool).expect(s.tool);
                for (k, _) in s.params {
                    assert!(tool.params.iter().any(|p| p.id == k), "{}.{k}", s.tool);
                }
            }
        }
    }
}
