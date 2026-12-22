use crate::*;
use serde_json::Value;

pub const TOOL: Tool = Tool {
    id: "types",
    pack: "data",
    category: Category::Data,
    name: t("JSON'dan tip üretici", "JSON to types"),
    summary: t(
        "Örnek JSON'dan TypeScript, Rust veya Go tipleri çıkarır.",
        "Generate TypeScript, Rust or Go types from sample JSON.",
    ),
    keywords: "json typescript rust go struct interface serde quicktype tip sınıf",
    input: Some(Input {
        label: t("Örnek JSON", "Sample JSON"),
        example: t(
            r#"{"id":7,"full_name":"Ada","email":null,"posts":[{"id":1,"title":"Merhaba"},{"id":2,"title":"Rust","draft":true}]}"#,
            r#"{"id":7,"full_name":"Ada","email":null,"posts":[{"id":1,"title":"Hello"},{"id":2,"title":"Rust","draft":true}]}"#,
        ),
    }),
    params: &[
        Param::select(
            "lang",
            t("Dil", "Language"),
            &[("ts", same("TypeScript")), ("rust", same("Rust")), ("go", same("Go"))],
            "ts",
        ),
        Param::text("name", t("Kök tipin adı", "Root type name"), "Root"),
    ],
    run,
};

#[derive(Clone, Debug, PartialEq)]
enum Ty {
    /// Yalnızca null ya da boş liste görüldü.
    Unknown,
    Bool,
    Int,
    Float,
    Str,
    Any,
    List(Box<Ty>),
    /// (alan, tip, isteğe bağlı mı)
    Obj(Vec<(String, Ty, bool)>),
    Null(Box<Ty>),
}

fn infer(v: &Value) -> Ty {
    match v {
        Value::Null => Ty::Null(Box::new(Ty::Unknown)),
        Value::Bool(_) => Ty::Bool,
        Value::Number(n) if n.is_i64() || n.is_u64() => Ty::Int,
        Value::Number(_) => Ty::Float,
        Value::String(_) => Ty::Str,
        Value::Array(a) => Ty::List(Box::new(a.iter().map(infer).fold(Ty::Unknown, merge))),
        Value::Object(o) => Ty::Obj(o.iter().map(|(k, v)| (k.clone(), infer(v), false)).collect()),
    }
}

fn merge(a: Ty, b: Ty) -> Ty {
    match (a, b) {
        (a, b) if a == b => a,
        (Ty::Unknown, x) | (x, Ty::Unknown) => x,
        (Ty::Null(a), Ty::Null(b)) => Ty::Null(Box::new(merge(*a, *b))),
        (Ty::Null(a), b) | (b, Ty::Null(a)) => Ty::Null(Box::new(merge(*a, b))),
        (Ty::Int, Ty::Float) | (Ty::Float, Ty::Int) => Ty::Float,
        (Ty::List(a), Ty::List(b)) => Ty::List(Box::new(merge(*a, *b))),
        (Ty::Obj(a), Ty::Obj(b)) => {
            // Binlerce satırlık listelerde de doğrusal kalsın.
            let mut right: std::collections::HashMap<_, _> =
                b.iter().map(|(k, t, o)| (k.clone(), (t.clone(), *o))).collect();
            let mut out: Vec<_> = a
                .into_iter()
                .map(|(k, t, opt)| match right.remove(&k) {
                    Some((t2, opt2)) => (k, merge(t, t2), opt || opt2),
                    None => (k, t, true),
                })
                .collect();
            out.extend(b.into_iter().filter(|(k, ..)| right.contains_key(k)).map(|(k, t, _)| (k, t, true)));
            Ty::Obj(out)
        }
        _ => Ty::Any,
    }
}

struct Gen<'a> {
    lang: &'a str,
    out: Vec<String>,
    names: std::collections::HashSet<String>,
}

impl Gen<'_> {
    fn ty(&mut self, ty: &Ty, hint: &str) -> String {
        let l = self.lang;
        let pick = |ts: &str, rust: &str, go: &str| match l {
            "ts" => ts.to_string(),
            "rust" => rust.to_string(),
            _ => go.to_string(),
        };
        match ty {
            Ty::Unknown | Ty::Any => pick("unknown", "serde_json::Value", "any"),
            Ty::Bool => pick("boolean", "bool", "bool"),
            Ty::Int => pick("number", "i64", "int64"),
            Ty::Float => pick("number", "f64", "float64"),
            Ty::Str => pick("string", "String", "string"),
            Ty::Null(t) => {
                let t = self.ty(t, hint);
                match l {
                    "ts" if t == "unknown" => t,
                    "ts" => format!("{t} | null"),
                    "rust" => format!("Option<{t}>"),
                    _ if t == "any" || t.starts_with("[]") => t,
                    _ => format!("*{t}"),
                }
            }
            Ty::List(t) => {
                let t = self.ty(t, hint.strip_suffix('s').filter(|h| h.len() > 1).unwrap_or(hint));
                match l {
                    "ts" if t.contains(' ') => format!("({t})[]"),
                    "ts" => format!("{t}[]"),
                    "rust" => format!("Vec<{t}>"),
                    _ => format!("[]{t}"),
                }
            }
            Ty::Obj(fields) => {
                let base = pascal(hint);
                let mut name = base.clone();
                let mut n = 2;
                while !self.names.insert(name.clone()) {
                    name = format!("{base}{n}");
                    n += 1;
                }
                // Kökün çıktının başında kalması için yer ayrılır.
                let slot = self.out.len();
                self.out.push(String::new());
                let mut used = std::collections::HashSet::new();
                let body: String =
                    fields.iter().map(|(k, t, opt)| self.field(k, t, *opt, &mut used)).collect();
                self.out[slot] = match l {
                    "ts" => format!("export interface {name} {{\n{body}}}\n"),
                    "rust" => format!(
                        "#[derive(Debug, Clone, Serialize, Deserialize)]\npub struct {name} {{\n{body}}}\n"
                    ),
                    _ => format!("type {name} struct {{\n{body}}}\n"),
                };
                name
            }
        }
    }

    fn field(
        &mut self,
        key: &str,
        ty: &Ty,
        opt: bool,
        used: &mut std::collections::HashSet<String>,
    ) -> String {
        let t = self.ty(ty, key);
        let quoted = serde_json::to_string(key).unwrap_or_default();
        let mut unique = |mut n: String| {
            while !used.insert(n.clone()) {
                n.push('_');
            }
            n
        };
        match self.lang {
            "ts" => {
                let plain = !key.is_empty()
                    && !key.starts_with(|c: char| c.is_ascii_digit())
                    && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$');
                let k = if plain { key } else { &quoted };
                format!("  {k}{}: {t};\n", if opt { "?" } else { "" })
            }
            "rust" => {
                let name = unique(snake(key));
                let rename =
                    if name == key { String::new() } else { format!("    #[serde(rename = {quoted})]\n") };
                let raw = if RUST_WORDS.contains(&name.as_str()) { "r#" } else { "" };
                if opt && !t.starts_with("Option<") {
                    format!(
                        "{rename}    #[serde(default, skip_serializing_if = \"Option::is_none\")]\n    pub {raw}{name}: Option<{t}>,\n"
                    )
                } else {
                    format!("{rename}    pub {raw}{name}: {t},\n")
                }
            }
            _ => {
                let name = unique(pascal(key));
                let omit = if opt { ",omitempty" } else { "" };
                format!("\t{name} {t} `json:\"{key}{omit}\"`\n")
            }
        }
    }
}

const RUST_WORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "dyn", "else", "enum", "extern", "fn", "for", "if",
    "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "static", "struct",
    "trait", "type", "unsafe", "use", "where", "while", "gen", "box", "do", "final", "macro", "override",
    "priv", "try", "typeof", "unsized", "virtual", "yield", "abstract", "become",
];

fn words(s: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut lower = false;
    for c in s.chars() {
        if !c.is_ascii_alphanumeric() || (c.is_ascii_uppercase() && lower) {
            out.push(String::new());
        }
        if c.is_ascii_alphanumeric() {
            out.last_mut().expect("en az bir kelime").push(c.to_ascii_lowercase());
        }
        lower = c.is_ascii_lowercase() || c.is_ascii_digit();
    }
    out.retain(|w| !w.is_empty());
    out
}

fn pascal(s: &str) -> String {
    let n: String = words(s).iter().map(|w| format!("{}{}", w[..1].to_ascii_uppercase(), &w[1..])).collect();
    if n.is_empty() || n.starts_with(|c: char| c.is_ascii_digit()) { format!("T{n}") } else { n }
}

fn snake(s: &str) -> String {
    let n = words(s).join("_");
    match n.as_str() {
        "self" | "super" | "crate" => format!("{n}_"),
        _ if n.is_empty() || n.starts_with(|c: char| c.is_ascii_digit()) => format!("f_{n}"),
        _ => n,
    }
}

fn run(c: &Ctx) -> Res {
    let ty = infer(&super::json::parse(c)?);
    let lang = c.get("lang");
    let mut g = Gen { lang, out: vec![], names: Default::default() };
    if lang == "rust" {
        // Üretilen dosyanın içe aktardığı adlarla çakışma olmasın.
        g.names.extend(["Serialize", "Deserialize", "String", "Vec", "Option"].map(String::from));
    }
    let root = g.ty(&ty, c.get("name"));
    if !matches!(ty, Ty::Obj(_)) {
        let name = pascal(c.get("name"));
        let name = if g.names.contains(&name) { format!("{name}List") } else { name };
        g.out.insert(
            0,
            match lang {
                "ts" => format!("export type {name} = {root};\n"),
                "rust" => format!("pub type {name} = {root};\n"),
                _ => format!("type {name} {root}\n"),
            },
        );
    }
    let (head, ext) = match lang {
        "ts" => ("", "ts"),
        "rust" => ("use serde::{Deserialize, Serialize};\n\n", "rs"),
        _ => ("package main\n\n", "go"),
    };
    Ok(Output::file(format!("{head}{}", g.out.join("\n")), ext))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn go(input: &str, lang: &str) -> String {
        TOOL.run(input, &[("lang".into(), lang.into())].into(), &Env::default()).unwrap().text
    }

    #[test]
    fn merges_array_items() {
        let ts = go(r#"{"posts":[{"id":1},{"id":2.5,"x-y":null}]}"#, "ts");
        assert!(ts.contains("posts: Post[];"), "{ts}");
        assert!(ts.contains("id: number;"));
        assert!(ts.contains("\"x-y\"?: unknown;"), "{ts}");
    }

    #[test]
    fn rust_is_valid_looking() {
        let rs = go(r#"{"type":"a","fullName":"b","n":[{"a":1},{}]}"#, "rust");
        assert!(rs.contains("pub r#type: String"), "{rs}");
        assert!(rs.contains("rename = \"fullName\"") && rs.contains("pub full_name"), "{rs}");
        assert!(rs.contains("Option<i64>"), "{rs}");
        assert!(go("[{\"a\":1}]", "rust").contains("pub type RootList = Vec<Root>"));
    }
}
