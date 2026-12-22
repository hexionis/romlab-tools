//! Bir aracın tanımı. Web formu, API şeması, CLI argümanları ve MCP
//! açıklamaları buradaki tek tanımdan üretilir.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    Tr,
    #[default]
    En,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::Tr => "tr",
            Lang::En => "en",
        }
    }
}

/// İki dilli metin.
#[derive(Clone, Copy, Debug)]
pub struct T {
    pub tr: &'static str,
    pub en: &'static str,
}

pub const fn t(tr: &'static str, en: &'static str) -> T {
    T { tr, en }
}

/// Dile göre değişmeyen metin (JSON, SHA-256...).
pub const fn same(s: &'static str) -> T {
    T { tr: s, en: s }
}

impl T {
    pub fn get(self, lang: Lang) -> &'static str {
        match lang {
            Lang::Tr => self.tr,
            Lang::En => self.en,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Category {
    Data,
    Text,
    Encode,
    Hardware,
    Ops,
    Ai,
    Design,
}

impl Category {
    pub const ALL: [Category; 7] = [
        Category::Data,
        Category::Text,
        Category::Encode,
        Category::Hardware,
        Category::Ops,
        Category::Ai,
        Category::Design,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Category::Data => "data",
            Category::Text => "text",
            Category::Encode => "encode",
            Category::Hardware => "hardware",
            Category::Ops => "devops",
            Category::Ai => "ai",
            Category::Design => "design",
        }
    }

    pub fn name(self) -> T {
        match self {
            Category::Data => t("Veri", "Data"),
            Category::Text => t("Metin", "Text"),
            Category::Encode => t("Kodlama ve kimlik", "Encoding & identity"),
            Category::Hardware => t("Donanım", "Hardware"),
            Category::Ops => t("DevOps ve ağ", "DevOps & network"),
            Category::Ai => t("Yapay zekâ", "AI"),
            Category::Design => t("Tasarım", "Design"),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Select(&'static [(&'static str, T)]),
    Number { min: f64, max: f64 },
    Text,
    LongText,
    Flag,
}

#[derive(Clone, Copy, Debug)]
pub struct Param {
    pub id: &'static str,
    pub label: T,
    pub kind: Kind,
    pub default: &'static str,
}

impl Param {
    pub const fn select(
        id: &'static str,
        label: T,
        options: &'static [(&'static str, T)],
        default: &'static str,
    ) -> Self {
        Param { id, label, kind: Kind::Select(options), default }
    }
    pub const fn number(id: &'static str, label: T, min: f64, max: f64, default: &'static str) -> Self {
        Param { id, label, kind: Kind::Number { min, max }, default }
    }
    pub const fn text(id: &'static str, label: T, default: &'static str) -> Self {
        Param { id, label, kind: Kind::Text, default }
    }
    pub const fn long_text(id: &'static str, label: T, default: &'static str) -> Self {
        Param { id, label, kind: Kind::LongText, default }
    }
    pub const fn flag(id: &'static str, label: T, default: &'static str) -> Self {
        Param { id, label, kind: Kind::Flag, default }
    }

    fn check(&self, value: &str, lang: Lang) -> Result<(), String> {
        match self.kind {
            Kind::Select(options) if !options.iter().any(|(id, _)| *id == value) => {
                let list: Vec<_> = options.iter().map(|(id, _)| *id).collect();
                Err(format!(
                    "{}: {} ({})",
                    self.id,
                    t("geçersiz seçenek", "invalid option").get(lang),
                    list.join(", ")
                ))
            }
            Kind::Number { min, max } => match value.trim().parse::<f64>() {
                Ok(n) if n >= min && n <= max => Ok(()),
                _ => Err(format!(
                    "{}: {} {min}–{max}",
                    self.id,
                    t("sayı aralığı", "expected a number in").get(lang)
                )),
            },
            Kind::Flag if !matches!(value, "true" | "false") => Err(format!("{}: true | false", self.id)),
            _ => Ok(()),
        }
    }

    fn schema(&self, lang: Lang) -> Value {
        let mut s = match self.kind {
            Kind::Select(options) => {
                json!({"type": "string", "enum": options.iter().map(|o| o.0).collect::<Vec<_>>()})
            }
            Kind::Number { min, max } => json!({"type": "number", "minimum": min, "maximum": max}),
            Kind::Text | Kind::LongText => json!({"type": "string"}),
            Kind::Flag => json!({"type": "boolean"}),
        };
        s["description"] = self.label.get(lang).into();
        s["default"] = match self.kind {
            Kind::Number { .. } | Kind::Flag => serde_json::from_str(self.default).unwrap_or(Value::Null),
            _ => self.default.into(),
        };
        s
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Input {
    pub label: T,
    /// Araç sayfasında hazır gelen, testlerde de çalıştırılan örnek.
    pub example: T,
}

pub struct Tool {
    pub id: &'static str,
    /// Tarayıcıda bu aracı taşıyan WASM paketi.
    pub pack: &'static str,
    pub category: Category,
    pub name: T,
    pub summary: T,
    /// Aramada bulunması için ek kelimeler (iki dil birlikte).
    pub keywords: &'static str,
    /// `None`: araç girdi istemez (ör. UUID üretici).
    pub input: Option<Input>,
    pub params: &'static [Param],
    pub run: fn(&Ctx) -> Res,
}

pub type Params = BTreeMap<String, String>;
/// JSON'dan gelen ayarlar: sayı ve mantıksal değerler metne çevrilir.
pub fn params_from_json(v: &Value) -> Result<Params, String> {
    match v {
        Value::Null => Ok(Params::new()),
        Value::Object(o) => o
            .iter()
            .map(|(k, v)| match v {
                Value::String(s) => Ok((k.clone(), s.clone())),
                Value::Number(_) | Value::Bool(_) => Ok((k.clone(), v.to_string())),
                _ => Err(format!("params.{k}: string, number or boolean expected")),
            })
            .collect(),
        _ => Err("params: object expected".into()),
    }
}

pub type Res = Result<Output, String>;

/// Ana makineden gelen, aracın kendi başına bilemeyeceği şeyler. Araçlar saate
/// ya da rastgeleliğe doğrudan erişmez; böylece her yerde aynı çalışır ve test
/// edilebilir.
#[derive(Clone, Debug, Default)]
pub struct Env {
    pub now_ms: i64,
    pub entropy: Vec<u8>,
    pub lang: Lang,
}

pub struct Ctx<'a> {
    pub input: &'a str,
    pub env: &'a Env,
    pub(crate) params: Params,
}

impl Ctx<'_> {
    pub fn get(&self, id: &str) -> &str {
        self.params.get(id).map(String::as_str).unwrap_or("")
    }
    pub fn num(&self, id: &str) -> f64 {
        self.get(id).trim().parse().unwrap_or(0.0)
    }
    pub fn flag(&self, id: &str) -> bool {
        self.get(id) == "true"
    }
    pub fn t(&self, tr: &'static str, en: &'static str) -> &'static str {
        t(tr, en).get(self.env.lang)
    }
}

/// Girdi üst sınırı; sunucudaki gövde sınırıyla aynıdır.
pub const MAX_INPUT: usize = 1024 * 1024;

impl Tool {
    pub fn run(&self, input: &str, params: &Params, env: &Env) -> Res {
        let lang = env.lang;
        if input.len() > MAX_INPUT {
            return Err(t("Girdi 1 MB sınırını aşıyor.", "Input exceeds the 1 MB limit.").get(lang).into());
        }
        if let Some(unknown) = params.keys().find(|k| !self.params.iter().any(|p| p.id == *k)) {
            let known: Vec<_> = self.params.iter().map(|p| p.id).collect();
            return Err(format!(
                "{unknown}: {} ({})",
                t("bilinmeyen ayar", "unknown parameter").get(lang),
                known.join(", ")
            ));
        }
        let mut full = Params::new();
        for p in self.params {
            let value = params.get(p.id).map(String::as_str).unwrap_or(p.default);
            p.check(value, lang)?;
            full.insert(p.id.into(), value.into());
        }
        (self.run)(&Ctx { input, env, params: full })
    }

    /// API ve MCP için JSON Schema.
    pub fn schema(&self, lang: Lang) -> Value {
        let mut props = Map::new();
        let mut required = vec![];
        if let Some(i) = self.input {
            props.insert(
                "input".into(),
                json!({"type": "string", "description": i.label.get(lang), "examples": [i.example.get(lang)]}),
            );
            required.push("input");
        }
        if !self.params.is_empty() {
            let params: Map<_, _> = self.params.iter().map(|p| (p.id.to_string(), p.schema(lang))).collect();
            props.insert(
                "params".into(),
                json!({"type": "object", "properties": params, "additionalProperties": false}),
            );
        }
        json!({"type": "object", "properties": props, "required": required})
    }

    pub fn describe(&self, lang: Lang) -> Value {
        json!({
            "id": self.id,
            "name": self.name.get(lang),
            "summary": self.summary.get(lang),
            "category": self.category.id(),
            "pack": self.pack,
            "schema": self.schema(lang),
        })
    }
}

/// Bir aracın sonucu. `text` zincirde sonraki araca akan değerdir; `blocks`
/// aynı sonucun görsel anlatımıdır. Arayüz blokları tanır, aracı tanımaz.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Output {
    pub text: String,
    /// Dosya uzantısı (indirirken kullanılır).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ext: Option<&'static str>,
    /// Bloklar `text`i zaten gösteriyorsa web arayüzü metni tekrar etmez.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub text_hidden: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Block {
    /// Ad–değer listesi; her değer tek tıkla kopyalanır.
    Pairs {
        title: String,
        rows: Vec<(String, String)>,
    },
    Table {
        title: String,
        head: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    /// Renkli parçalara bölünmüş metin. `kind`: "", "hit", "alt".
    Marks {
        title: String,
        parts: Vec<(String, &'static str)>,
    },
    /// `op`: " ", "+", "-". `parts`: (metin, vurgulu mu).
    Diff {
        lines: Vec<DiffLine>,
    },
    /// Tıklanabilir bitler. `bind`: tıklanınca güncellenecek ayar ("input" = ana girdi).
    Bits {
        width: u32,
        value: String,
        bind: String,
        fields: Vec<BitField>,
    },
    Notes {
        title: String,
        items: Vec<Note>,
    },
    Swatches {
        title: String,
        colors: Vec<(String, String)>,
    },
}

#[derive(Clone, Debug, Serialize)]
pub struct DiffLine {
    pub op: &'static str,
    pub old: Option<usize>,
    pub new: Option<usize>,
    pub parts: Vec<(String, bool)>,
}

#[derive(Clone, Debug, Serialize)]
pub struct BitField {
    pub name: String,
    pub hi: u32,
    pub lo: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Note {
    /// "error", "warn", "info", "ok"
    pub level: &'static str,
    pub line: Option<usize>,
    pub text: String,
}

impl Output {
    pub fn text(text: impl Into<String>) -> Self {
        Output { text: text.into(), ..Default::default() }
    }
    pub fn file(text: impl Into<String>, ext: &'static str) -> Self {
        Output { text: text.into(), ext: Some(ext), ..Default::default() }
    }
    pub fn block(mut self, block: Block) -> Self {
        self.blocks.push(block);
        self
    }
    /// Sonucu ad–değer listesi olan araçlar için.
    pub fn pairs(title: &str, rows: Vec<(String, String)>) -> Self {
        let text = rows.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("\n");
        Output {
            text,
            text_hidden: true,
            blocks: vec![Block::Pairs { title: title.into(), rows }],
            ..Default::default()
        }
    }
}
