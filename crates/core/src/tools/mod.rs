//! Araç kaydı. Yeni araç: ilgili pakete bir dosya + aşağıya bir satır.

use crate::Tool;

#[cfg(feature = "data")]
mod data;
#[cfg(feature = "design")]
mod design;
#[cfg(feature = "encode")]
mod encode;
#[cfg(feature = "hardware")]
mod hardware;
#[cfg(feature = "ops")]
mod ops;
#[cfg(feature = "regex")]
mod regex;
#[cfg(feature = "text")]
mod text;

static TOOLS: &[&Tool] = &[
    #[cfg(feature = "data")]
    &data::convert::TOOL,
    #[cfg(feature = "data")]
    &data::json::TOOL,
    #[cfg(feature = "data")]
    &data::types::TOOL,
    #[cfg(feature = "regex")]
    &regex::TOOL,
    #[cfg(feature = "text")]
    &text::diff::TOOL,
    #[cfg(feature = "text")]
    &text::case::TOOL,
    #[cfg(feature = "encode")]
    &encode::codec::TOOL,
    #[cfg(feature = "encode")]
    &encode::hash::TOOL,
    #[cfg(feature = "encode")]
    &encode::jwt::TOOL,
    #[cfg(feature = "encode")]
    &encode::uuid::TOOL,
    #[cfg(feature = "encode")]
    &encode::password::TOOL,
    #[cfg(feature = "encode")]
    &encode::timestamp::TOOL,
    #[cfg(feature = "hardware")]
    &hardware::number::TOOL,
    #[cfg(feature = "hardware")]
    &hardware::register::TOOL,
    #[cfg(feature = "hardware")]
    &hardware::resistor::TOOL,
    #[cfg(feature = "hardware")]
    &hardware::divider::TOOL,
    #[cfg(feature = "hardware")]
    &hardware::led::TOOL,
    #[cfg(feature = "ops")]
    &ops::dockerfile::TOOL,
    #[cfg(feature = "ops")]
    &ops::subnet::TOOL,
    #[cfg(feature = "ops")]
    &ops::cron::TOOL,
    #[cfg(feature = "ops")]
    &ops::chmod::TOOL,
    #[cfg(feature = "data")]
    &data::agents::TOOL,
    #[cfg(feature = "design")]
    &design::color::TOOL,
];

/// Bu derlemede bulunan araçlar.
pub fn tools() -> &'static [&'static Tool] {
    TOOLS
}

pub fn find(id: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.id == id).copied()
}

/// Kelimelerin hepsini içeren araçlar; adı eşleşenler önce gelir.
pub fn search(query: &str) -> Vec<&'static Tool> {
    let q = query.to_lowercase();
    let words: Vec<_> = q.split_whitespace().collect();
    let mut hits: Vec<_> = TOOLS
        .iter()
        .filter_map(|t| {
            let name = format!("{} {} {}", t.id, t.name.tr, t.name.en).to_lowercase();
            let all = format!("{name} {} {} {}", t.summary.tr, t.summary.en, t.keywords).to_lowercase();
            words
                .iter()
                .all(|w| all.contains(w))
                .then(|| (words.iter().filter(|w| !name.contains(*w)).count(), *t))
        })
        .collect();
    hits.sort_by_key(|h| h.0);
    hits.into_iter().map(|h| h.1).collect()
}

#[cfg(all(test, feature = "all"))]
mod tests {
    use crate::*;
    use std::collections::HashSet;

    fn env(lang: Lang) -> Env {
        Env { now_ms: 1_767_225_600_000, entropy: vec![7; 32], lang }
    }

    #[test]
    fn definitions_are_sound() {
        let mut ids = HashSet::new();
        for tool in tools() {
            assert!(ids.insert(tool.id), "{} iki kez", tool.id);
            assert!(tool.id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'));
            let mut params = HashSet::from(["input"]);
            for p in tool.params {
                assert!(params.insert(p.id), "{}.{} iki kez", tool.id, p.id);
            }
        }
    }

    /// Her aracın örneği iki dilde de hatasız çalışmalı.
    #[test]
    fn every_example_runs() {
        for tool in tools() {
            for lang in [Lang::Tr, Lang::En] {
                let input = tool.input.map_or("", |i| i.example.get(lang));
                let out = tool
                    .run(input, &Params::new(), &env(lang))
                    .unwrap_or_else(|e| panic!("{}: {e}", tool.id));
                assert!(!out.text.is_empty(), "{}", tool.id);
            }
        }
    }

    /// Hiçbir girdi aracı çökertmemeli; hata dönmesi serbest.
    #[test]
    fn hostile_input_never_panics() {
        let deep = "[".repeat(5000);
        let long = "a".repeat(20_000);
        for tool in tools() {
            for input in [
                "",
                " ",
                "\0",
                "\n\n",
                "-",
                "ü",
                "🦀🦀",
                "0",
                "-1",
                "99999999999999999999999",
                "%",
                "\\",
                "\"",
                "{",
                "[]",
                "{}",
                "null",
                "a: b: c",
                "&a [*a]",
                "=",
                "1/0",
                "::/",
                "NaN",
                "\u{feff}{}",
                "FROM\nRUN\nCOPY\nENV\nCMD",
                &deep,
                &long,
            ] {
                let _ = tool.run(input, &Params::new(), &env(Lang::Tr));
                for p in tool.params {
                    let _ = tool.run(input, &[(p.id.into(), input.into())].into(), &env(Lang::En));
                    let _ = tool.run(
                        tool.input.map_or("", |i| i.example.en),
                        &[(p.id.into(), input.into())].into(),
                        &env(Lang::En),
                    );
                }
            }
        }
    }
}
