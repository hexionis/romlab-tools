use crate::*;

pub const TOOL: Tool = Tool {
    id: "case",
    pack: "text",
    category: Category::Text,
    name: t("İsim biçimleri", "Case converter"),
    summary: t(
        "camelCase, snake_case, kebab-case ve diğerleri; Türkçe harfleri doğru çevirir.",
        "camelCase, snake_case, kebab-case and friends, with slug support.",
    ),
    keywords: "camel snake kebab pascal slug case büyük küçük harf url isim değişken variable",
    input: Some(Input {
        label: t("Metin (her satır ayrı)", "Text (one per line)"),
        example: t("Kullanıcı giriş sayısı", "User login count"),
    }),
    params: &[Param::select(
        "to",
        t("Zincire aktarılan biçim", "Format passed down the chain"),
        &[
            ("camel", same("camelCase")),
            ("pascal", same("PascalCase")),
            ("snake", same("snake_case")),
            ("constant", same("CONSTANT_CASE")),
            ("kebab", same("kebab-case")),
            ("slug", same("slug")),
        ],
        "camel",
    )],
    run,
};

fn words(s: &str) -> Vec<String> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = vec![String::new()];
    for (i, &c) in chars.iter().enumerate() {
        if !c.is_alphanumeric() {
            out.push(String::new());
            continue;
        }
        let prev = i.checked_sub(1).map(|i| chars[i]);
        let next = chars.get(i + 1);
        // "HTTPServer" → HTTP, Server; "userName" → user, Name
        let starts = c.is_uppercase()
            && prev.is_some_and(|p| {
                p.is_lowercase()
                    || p.is_numeric()
                    || p.is_uppercase() && next.is_some_and(|n| n.is_lowercase())
            });
        if starts {
            out.push(String::new());
        }
        out.last_mut().expect("en az bir kelime").push(c);
    }
    out.retain(|w| !w.is_empty());
    out
}

fn ascii(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'ç' | 'Ç' => 'c',
            'ğ' | 'Ğ' => 'g',
            'ı' | 'İ' | 'î' | 'Î' | 'í' => 'i',
            'ö' | 'Ö' | 'ô' | 'ó' => 'o',
            'ş' | 'Ş' => 's',
            'ü' | 'Ü' | 'û' | 'ú' => 'u',
            'â' | 'Â' | 'á' | 'à' | 'ä' => 'a',
            'é' | 'è' | 'ê' => 'e',
            'ñ' => 'n',
            c => c.to_ascii_lowercase(),
        })
        .filter(char::is_ascii_alphanumeric)
        .collect()
}

pub fn convert(s: &str, to: &str) -> String {
    let w: Vec<String> = words(s).iter().map(|w| ascii(w)).filter(|w| !w.is_empty()).collect();
    let cap = |w: &String| format!("{}{}", w[..1].to_uppercase(), &w[1..]);
    match to {
        "camel" => w.iter().enumerate().map(|(i, x)| if i == 0 { x.clone() } else { cap(x) }).collect(),
        "pascal" => w.iter().map(cap).collect(),
        "snake" => w.join("_"),
        "constant" => w.join("_").to_uppercase(),
        _ => w.join("-"),
    }
}

fn run(c: &Ctx) -> Res {
    let all = |to: &str| c.input.lines().map(|l| convert(l, to)).collect::<Vec<_>>().join("\n");
    let rows =
        ["camel", "pascal", "snake", "constant", "kebab"].map(|f| (convert(f, "pascal"), all(f))).to_vec();
    Ok(Output::text(all(c.get("to")))
        .block(Block::Pairs { title: c.t("Bütün biçimler", "Every format").into(), rows }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts() {
        assert_eq!(convert("Kullanıcı Giriş SAYISI", "camel"), "kullaniciGirisSayisi");
        assert_eq!(convert("parseHTTPServer2", "snake"), "parse_http_server2");
        assert_eq!(convert("İstanbul'un ışığı!", "slug"), "istanbul-un-isigi");
        assert_eq!(convert("日本", "camel"), "");
    }
}
