use crate::*;
use serde_json::Value;

pub const TOOL: Tool = Tool {
    id: "json",
    pack: "data",
    category: Category::Data,
    name: t("JSON düzenleyici", "JSON formatter"),
    summary: t(
        "JSON'u doğrular, girintiler, sıkıştırır; hatanın yerini gösterir.",
        "Validate, indent or minify JSON and pinpoint errors.",
    ),
    keywords: "json format pretty minify beautify validate lint güzelleştir sıkıştır doğrula",
    input: Some(Input {
        label: same("JSON"),
        example: same(r#"{"name":"romlab","tags":["rust","wasm"],"stars":128,"active":true}"#),
    }),
    params: &[
        Param::select(
            "indent",
            t("Girinti", "Indent"),
            &[
                ("2", t("2 boşluk", "2 spaces")),
                ("4", t("4 boşluk", "4 spaces")),
                ("tab", same("Tab")),
                ("0", t("Sıkıştır", "Minify")),
            ],
            "2",
        ),
        Param::flag("sort", t("Anahtarları sırala", "Sort keys"), "false"),
    ],
    run,
};

fn run(c: &Ctx) -> Res {
    let mut v: Value = parse(c)?;
    if c.flag("sort") {
        v.sort_all_objects();
    }
    let text = match c.get("indent") {
        "0" => v.to_string(),
        n => {
            let indent = match n {
                "4" => "    ",
                "tab" => "\t",
                _ => "  ",
            };
            pretty(&v, indent)
        }
    };
    Ok(Output::file(text, "json"))
}

pub fn pretty(v: &Value, indent: &str) -> String {
    use serde::Serialize;
    let mut buf = vec![];
    let fmt = serde_json::ser::PrettyFormatter::with_indent(indent.as_bytes());
    let mut ser = serde_json::Serializer::with_formatter(&mut buf, fmt);
    v.serialize(&mut ser).expect("bellek içi yazım");
    String::from_utf8(buf).expect("JSON UTF-8'dir")
}

/// Hatalı satırı ve yerini gösteren JSON okuyucu.
pub fn parse(c: &Ctx) -> Result<Value, String> {
    serde_json::from_str(c.input).map_err(|e| {
        let line = c.input.lines().nth(e.line().saturating_sub(1)).unwrap_or("");
        // Uzun tek satırlık JSON'da yalnızca hatanın çevresi gösterilir.
        let chars: Vec<char> =
            String::from_utf8_lossy(&line.as_bytes()[..e.column().saturating_sub(1).min(line.len())])
                .chars()
                .collect();
        let start = chars.len().saturating_sub(40);
        let near: String = line.chars().skip(start).take(60).collect();
        let what = e.to_string();
        let what = what.split(" at line").next().unwrap_or("");
        format!(
            "{} {}, {} {}: {what}\n{near}\n{}^",
            c.t("Satır", "Line"),
            e.line(),
            c.t("sütun", "column"),
            e.column(),
            " ".repeat(chars.len() - start),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn go(input: &str, p: &[(&str, &str)]) -> Res {
        let p = p.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        TOOL.run(input, &p, &Env::default())
    }

    #[test]
    fn keeps_big_numbers_and_order() {
        let s = r#"{"z":12345678901234567890123,"a":1.10}"#;
        assert_eq!(go(s, &[("indent", "0")]).unwrap().text, s);
        assert!(go(s, &[("indent", "0"), ("sort", "true")]).unwrap().text.starts_with("{\"a\""));
    }

    #[test]
    fn points_at_error() {
        let e = go("{\n  \"ü\": 1,\n}", &[]).unwrap_err();
        assert!(e.contains("Line 3"), "{e}");
        assert!(go("", &[]).is_err());
        assert!(go("ü", &[]).is_err());
    }
}
