use crate::*;
use serde_json::{Map, Number, Value};

const FORMATS: &[(&str, T)] =
    &[("json", same("JSON")), ("yaml", same("YAML")), ("toml", same("TOML")), ("csv", same("CSV"))];

pub const TOOL: Tool = Tool {
    id: "convert",
    pack: "data",
    category: Category::Data,
    name: t("Biçim çevirici", "Format converter"),
    summary: t("JSON, YAML, TOML ve CSV arasında çevirir.", "Convert between JSON, YAML, TOML and CSV."),
    keywords: "json yaml toml csv convert dönüştür format çevir yml excel",
    input: Some(Input {
        label: t("Kaynak", "Source"),
        example: same("services:\n  web:\n    image: caddy:2\n    ports: [80, 443]\n    restart: always\n"),
    }),
    params: &[
        Param::select(
            "from",
            t("Kaynak biçim", "From"),
            &[
                ("auto", t("Kendin anla", "Auto")),
                ("json", same("JSON")),
                ("yaml", same("YAML")),
                ("toml", same("TOML")),
                ("csv", same("CSV")),
            ],
            "auto",
        ),
        Param::select("to", t("Hedef biçim", "To"), FORMATS, "json"),
    ],
    run,
};

fn run(c: &Ctx) -> Res {
    let from = match c.get("from") {
        "auto" => detect::detect(c.input, Lang::En)
            .iter()
            .find(|s| s.tool == "convert")
            .and_then(|s| s.params.iter().find(|p| p.0 == "from"))
            .map(|p| p.1.clone())
            .unwrap_or_else(|| {
                if c.input.trim_start().starts_with(['{', '[']) { "json" } else { "yaml" }.into()
            }),
        f => f.into(),
    };
    let v = match from.as_str() {
        "json" => super::json::parse(c)?,
        "yaml" => from_yaml(serde_norway::from_str(c.input).map_err(|e| format!("YAML: {e}"))?),
        "toml" => from_toml(toml::Value::Table(toml::from_str(c.input).map_err(|e| format!("TOML: {e}"))?)),
        _ => from_csv(c)?,
    };
    let (text, ext) = match c.get("to") {
        "json" => (super::json::pretty(&v, "  "), "json"),
        "yaml" => (serde_norway::to_string(&to_yaml(&v)).map_err(|e| e.to_string())?, "yaml"),
        "toml" => {
            let toml::Value::Table(table) = to_toml(&v, c)? else {
                return Err(c
                    .t("TOML'un kökü bir nesne olmalı.", "TOML needs an object at the root.")
                    .into());
            };
            (toml::to_string_pretty(&table).map_err(|e| e.to_string())?, "toml")
        }
        _ => (to_csv(&v, c)?, "csv"),
    };
    Ok(Output::file(text, ext))
}

fn from_yaml(v: serde_norway::Value) -> Value {
    use serde_norway::Value as Y;
    match v {
        Y::Null => Value::Null,
        Y::Bool(b) => b.into(),
        Y::Number(n) => match (n.as_i64(), n.as_u64()) {
            (Some(i), _) => i.into(),
            (_, Some(u)) => u.into(),
            // JSON'da karşılığı olmayan .nan/.inf metne döner.
            _ => Number::from_f64(n.as_f64().unwrap_or(f64::NAN))
                .map_or_else(|| Value::String(n.to_string()), Value::Number),
        },
        Y::String(s) => s.into(),
        Y::Sequence(s) => s.into_iter().map(from_yaml).collect(),
        Y::Mapping(m) => {
            let mut out = Map::new();
            for (k, v) in m {
                let v = from_yaml(v);
                match from_yaml(k) {
                    // `<<: *anchor` birleştirmesi: var olan anahtarlar ezilmez.
                    Value::String(k) if k == "<<" => {
                        let maps = if let Value::Array(a) = v { a } else { vec![v] };
                        for (k, v) in maps
                            .into_iter()
                            .filter_map(|m| match m {
                                Value::Object(o) => Some(o),
                                _ => None,
                            })
                            .flatten()
                        {
                            out.entry(k).or_insert(v);
                        }
                    }
                    Value::String(k) => {
                        out.insert(k, v);
                    }
                    k => {
                        out.insert(k.to_string(), v);
                    }
                }
            }
            Value::Object(out)
        }
        Y::Tagged(t) => from_yaml(t.value),
    }
}

fn to_yaml(v: &Value) -> serde_norway::Value {
    use serde_norway::Value as Y;
    match v {
        Value::Null => Y::Null,
        Value::Bool(b) => (*b).into(),
        Value::Number(n) => match (n.as_i64(), n.as_u64()) {
            (Some(i), _) => i.into(),
            (_, Some(u)) => u.into(),
            _ => match n.as_f64() {
                Some(f) if n.to_string().contains(['.', 'e', 'E']) => f.into(),
                _ => n.to_string().into(),
            },
        },
        Value::String(s) => s.as_str().into(),
        Value::Array(a) => Y::Sequence(a.iter().map(to_yaml).collect()),
        Value::Object(o) => Y::Mapping(o.iter().map(|(k, v)| (k.as_str().into(), to_yaml(v))).collect()),
    }
}

fn from_toml(v: toml::Value) -> Value {
    use toml::Value as V;
    match v {
        V::String(s) => s.into(),
        V::Integer(i) => i.into(),
        V::Float(f) => Number::from_f64(f).map_or_else(|| f.to_string().into(), Value::Number),
        V::Boolean(b) => b.into(),
        V::Datetime(d) => d.to_string().into(),
        V::Array(a) => a.into_iter().map(from_toml).collect(),
        V::Table(t) => Value::Object(t.into_iter().map(|(k, v)| (k, from_toml(v))).collect()),
    }
}

fn to_toml(v: &Value, c: &Ctx) -> Result<toml::Value, String> {
    use toml::Value as V;
    Ok(match v {
        Value::Null => {
            return Err(c
                .t("TOML'da null yoktur; o alanı kaldır.", "TOML has no null; remove that field.")
                .into());
        }
        Value::Bool(b) => V::Boolean(*b),
        Value::Number(n) => match (n.as_i64(), n.as_f64()) {
            (Some(i), _) => V::Integer(i),
            (_, Some(f)) if n.to_string().contains(['.', 'e', 'E']) => V::Float(f),
            _ => V::String(n.to_string()),
        },
        Value::String(s) => V::String(s.clone()),
        Value::Array(a) => V::Array(a.iter().map(|v| to_toml(v, c)).collect::<Result<_, _>>()?),
        Value::Object(o) => {
            V::Table(o.iter().map(|(k, v)| Ok((k.clone(), to_toml(v, c)?))).collect::<Result<_, String>>()?)
        }
    })
}

fn from_csv(c: &Ctx) -> Result<Value, String> {
    let head = c.input.lines().next().unwrap_or("");
    let sep = (*b",;\t")
        .into_iter()
        .max_by_key(|s| (head.bytes().filter(|b| b == s).count(), *s == b','))
        .unwrap_or(b',');
    let mut r = csv::ReaderBuilder::new().delimiter(sep).from_reader(c.input.as_bytes());
    let head = r.headers().map_err(|e| format!("CSV: {e}"))?.clone();
    r.records()
        .map(|row| {
            let row = row.map_err(|e| format!("CSV: {e}"))?;
            Ok(Value::Object(
                head.iter().zip(row.iter()).map(|(k, v)| (k.trim().to_string(), scalar(v))).collect(),
            ))
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Value::Array)
}

/// "007" veya telefon numarası gibi değerler bozulmasın diye yalnızca aynen
/// geri yazılabilen sayılar sayıya çevrilir.
fn scalar(s: &str) -> Value {
    match s {
        "true" => true.into(),
        "false" => false.into(),
        _ => match s.parse::<i64>() {
            Ok(i) if i.to_string() == s => i.into(),
            _ => match s.parse::<f64>() {
                Ok(f) if f.to_string() == s => Number::from_f64(f).map_or(s.into(), Value::Number),
                _ => s.into(),
            },
        },
    }
}

fn to_csv(v: &Value, c: &Ctx) -> Result<String, String> {
    let one = std::slice::from_ref(v);
    let rows = v.as_array().map(Vec::as_slice).unwrap_or(one);
    let mut head: Vec<&str> = vec![];
    let mut seen = std::collections::HashSet::new();
    for row in rows {
        let row = row
            .as_object()
            .ok_or(c.t("CSV için nesnelerden oluşan bir liste gerekir.", "CSV needs a list of objects."))?;
        head.extend(row.keys().map(String::as_str).filter(|k| seen.insert(*k)));
    }
    if head.len().saturating_mul(rows.len()) > 2_000_000 {
        return Err(c.t("Tablo çok büyük.", "The table is too large.").into());
    }
    let mut w = csv::Writer::from_writer(vec![]);
    w.write_record(&head).map_err(|e| e.to_string())?;
    for row in rows {
        w.write_record(head.iter().map(|k| match &row[*k] {
            Value::Null => String::new(),
            Value::String(s) => s.clone(),
            v => v.to_string(),
        }))
        .map_err(|e| e.to_string())?;
    }
    let bytes = w.into_inner().map_err(|e| e.to_string())?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn go(input: &str, from: &str, to: &str) -> Res {
        let p = [("from".into(), from.into()), ("to".into(), to.into())].into();
        TOOL.run(input, &p, &Env::default())
    }

    #[test]
    fn round_trips() {
        let json = "{\n  \"a\": 1,\n  \"b\": {\n    \"c\": [\n      1.5,\n      \"x\"\n    ]\n  }\n}";
        for f in ["yaml", "toml"] {
            let mid = go(json, "json", f).unwrap().text;
            assert_eq!(go(&mid, "auto", "json").unwrap().text, json, "{f}: {mid}");
        }
    }

    #[test]
    fn yaml_edge_cases() {
        let y = "base: &b {x: 1, y: 2}\nuse:\n  <<: *b\n  y: 3\n80: port\n";
        let v: Value = serde_json::from_str(&go(y, "yaml", "json").unwrap().text).unwrap();
        assert_eq!(v["use"]["x"].as_i64(), Some(1));
        assert_eq!(v["use"]["y"].as_i64(), Some(3));
        assert_eq!(v["80"], "port");
    }

    #[test]
    fn csv_keeps_leading_zeros() {
        let v = go("no;ad\n007;Ali\n42;Ece", "auto", "json").unwrap().text;
        assert!(v.contains("\"007\"") && v.contains("42"), "{v}");
        let back = go(&v, "json", "csv").unwrap().text;
        assert_eq!(back, "no,ad\n007,Ali\n42,Ece\n");
        assert!(go("[1,2]", "json", "csv").is_err());
        assert!(go("{\"a\":null}", "json", "toml").is_err());
    }
}
