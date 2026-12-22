use crate::*;
use fancy_regex::RegexBuilder;

pub const TOOL: Tool = Tool {
    id: "regex",
    pack: "regex",
    category: Category::Text,
    name: t("Görsel regex", "Visual regex"),
    summary: t(
        "Deseni metnin üstünde boyar, grupları listeler, parça parça açıklar.",
        "Paint matches on your text, list groups and explain the pattern piece by piece.",
    ),
    keywords: "regex regexp düzenli ifade match eşleşme replace değiştir grup lookahead",
    input: Some(Input {
        label: t("Denenecek metin", "Test text"),
        example: t(
            "Sipariş #1042 · 2026-03-14 · ada@romlab.dev\nSipariş #1043 · 2026-04-02 · can@example.com\n",
            "Order #1042 · 2026-03-14 · ada@romlab.dev\nOrder #1043 · 2026-04-02 · can@example.com\n",
        ),
    }),
    params: &[
        Param::text("pattern", t("Desen", "Pattern"), r"(?<user>[\w.]+)@(?<host>[\w.]+)"),
        Param::text("flags", t("Bayraklar (i m s x)", "Flags (i m s x)"), ""),
        Param::text("replace", t("Şununla değiştir ($1, ${ad})", "Replace with ($1, ${name})"), ""),
    ],
    run,
};

const MAX_MATCHES: usize = 1000;

fn run(c: &Ctx) -> Res {
    let pattern = c.get("pattern");
    let mut b = RegexBuilder::new(pattern);
    for f in c.get("flags").chars() {
        match f {
            'i' => b.case_insensitive(true),
            'm' => b.multi_line(true),
            's' => b.dot_matches_new_line(true),
            'x' => b.ignore_whitespace(true),
            'g' | 'u' | ' ' => &mut b, // JavaScript alışkanlığı; burada zaten açık.
            f => return Err(format!("{f}: {}", c.t("bilinmeyen bayrak", "unknown flag"))),
        };
    }
    let re = b.backtrack_limit(200_000).build().map_err(|e| e.to_string())?;
    let names: Vec<_> = re.capture_names().map(|n| n.map(str::to_string)).collect();

    let mut parts = vec![];
    let mut rows = vec![];
    let mut found = vec![];
    let mut replaced = String::new();
    let mut last = 0;
    for m in re.captures_iter(c.input).take(MAX_MATCHES) {
        let m = m.map_err(|e| e.to_string())?;
        let all = m.get(0).expect("0. grup hep vardır");
        if all.start() > last {
            parts.push((c.input[last..all.start()].to_string(), ""));
        }
        // Boş eşleşmeler de görünsün; yan yana eşleşmeler iki tonla ayrılır.
        parts.push((all.as_str().to_string(), if rows.len() % 2 == 0 { "hit" } else { "alt" }));
        replaced.push_str(&c.input[last..all.start()]);
        m.expand(c.get("replace"), &mut replaced);
        last = all.end();
        found.push(all.as_str().to_string());
        rows.push(
            (0..names.len()).map(|i| m.get(i).map_or("—".into(), |g| g.as_str().to_string())).collect(),
        );
    }
    parts.push((c.input[last..].to_string(), ""));
    replaced.push_str(&c.input[last..]);

    let n = rows.len();
    let more = if n == MAX_MATCHES { "+" } else { "" };
    let mut out = Output::text(if c.get("replace").is_empty() { found.join("\n") } else { replaced });
    out.text_hidden = c.get("replace").is_empty();
    out = out.block(Block::Marks { title: format!("{n}{more} {}", c.t("eşleşme", "matches")), parts });
    if n > 0 && names.len() > 1 {
        let head = names
            .into_iter()
            .enumerate()
            .map(|(i, n)| match (i, n) {
                (0, _) => c.t("Tamamı", "Match").into(),
                (_, Some(n)) => n,
                (i, _) => format!("${i}"),
            })
            .collect();
        out = out.block(Block::Table { title: c.t("Gruplar", "Groups").into(), head, rows });
    }
    Ok(out.block(Block::Pairs {
        title: c.t("Desenin anlamı", "What it means").into(),
        rows: explain(pattern, c),
    }))
}

/// Deseni parçalarına ayırıp her birini kısaca açıklar.
fn explain(p: &str, c: &Ctx) -> Vec<(String, String)> {
    let s: Vec<char> = p.chars().collect();
    let mut out: Vec<(String, String)> = vec![];
    let mut i = 0;
    let mut group = 0;
    while i < s.len() {
        let start = i;
        let mut text = match s[i] {
            '\\' => {
                i += 2;
                match s.get(start + 1) {
                    Some('d') => c.t("bir rakam", "a digit"),
                    Some('D') => c.t("rakam olmayan bir karakter", "a non-digit"),
                    Some('w') => c.t("harf, rakam ya da _", "a word character"),
                    Some('W') => c.t("harf, rakam, _ dışında bir karakter", "a non-word character"),
                    Some('s') => c.t("bir boşluk karakteri", "whitespace"),
                    Some('S') => c.t("boşluk olmayan bir karakter", "non-whitespace"),
                    Some('b') => c.t("kelime sınırı", "a word boundary"),
                    Some('B') => c.t("kelime sınırı olmayan yer", "not a word boundary"),
                    Some('n') => c.t("satır sonu", "a line break"),
                    Some('t') => c.t("sekme", "a tab"),
                    Some('p' | 'P') => {
                        while s.get(start + 2) == Some(&'{') && i < s.len() && s[i - 1] != '}' {
                            i += 1;
                        }
                        c.t("bir Unicode sınıfı", "a Unicode class")
                    }
                    Some(d) if d.is_ascii_digit() => {
                        c.t("önceki grubun aynısı", "same text as an earlier group")
                    }
                    _ => c.t("bu karakterin kendisi", "this exact character"),
                }
                .to_string()
            }
            '[' => {
                i += 1;
                let not = s.get(i) == Some(&'^');
                i += usize::from(not);
                i += usize::from(s.get(i) == Some(&']'));
                while i < s.len() && s[i] != ']' {
                    i += if s[i] == '\\' { 2 } else { 1 };
                }
                i += 1;
                if not {
                    c.t("bunların dışında bir karakter", "any character except these")
                } else {
                    c.t("bunlardan biri", "one of these")
                }
                .to_string()
            }
            '(' => {
                let rest: String = s[i + 1..].iter().take(3).collect();
                let named = rest.starts_with("?<") && !rest.starts_with("?<=") && !rest.starts_with("?<!")
                    || rest.starts_with("?P<");
                let (len, what) = if named {
                    group += 1;
                    let end = s[i..].iter().position(|c| *c == '>').unwrap_or(0);
                    let name: String = s[i..i + end].iter().skip_while(|c| **c != '<').skip(1).collect();
                    (end + 1, format!("{} {group}: {name}", c.t("grup", "group")))
                } else if rest.starts_with("?:") {
                    (3, c.t("yakalamayan grup", "non-capturing group").into())
                } else if rest.starts_with("?=") {
                    (3, c.t("ardından şu gelmeli", "followed by").into())
                } else if rest.starts_with("?!") {
                    (3, c.t("ardından şu gelmemeli", "not followed by").into())
                } else if rest.starts_with("?<=") {
                    (4, c.t("öncesinde şu olmalı", "preceded by").into())
                } else if rest.starts_with("?<!") {
                    (4, c.t("öncesinde şu olmamalı", "not preceded by").into())
                } else if rest.starts_with('?') {
                    (2, c.t("özel grup", "special group").into())
                } else {
                    group += 1;
                    (1, format!("{} {group}", c.t("grup", "group")))
                };
                i += len;
                what
            }
            ch => {
                i += 1;
                match ch {
                    ')' => c.t("grup sonu", "end of group"),
                    '.' => c.t("herhangi bir karakter", "any character"),
                    '^' => c.t("başlangıç", "start"),
                    '$' => c.t("bitiş", "end"),
                    '|' => c.t("ya da", "or"),
                    _ => {
                        while i < s.len()
                            && !"\\[(|).^$*+?{".contains(s[i])
                            && !s.get(i + 1).is_some_and(|n| "*+?{".contains(*n))
                        {
                            i += 1;
                        }
                        c.t("aynen bu metin", "this exact text")
                    }
                }
                .to_string()
            }
        };
        i = i.min(s.len());
        let repeat = match s.get(i) {
            Some('*') => Some(c.t("sıfır ya da daha çok kez", "zero or more times").to_string()),
            Some('+') => Some(c.t("bir ya da daha çok kez", "one or more times").to_string()),
            Some('?') => Some(c.t("isteğe bağlı", "optional").to_string()),
            Some('{') => s[i..].iter().position(|c| *c == '}').map(|e| {
                let n: String = s[i + 1..i + e].iter().collect();
                i += e;
                format!("{} {}", n.replace(',', "–"), c.t("kez", "times"))
            }),
            _ => None,
        };
        if let Some(r) = repeat {
            i += 1;
            text = format!("{text}, {r}");
            if s.get(i) == Some(&'?') {
                i += 1;
                text += c.t(" (olabildiğince az)", " (as few as possible)");
            }
        }
        out.push((s[start..i].iter().collect(), text));
        if out.len() == 60 {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn go(text: &str, pat: &str, rep: &str) -> Res {
        let p = [("pattern".into(), pat.into()), ("replace".into(), rep.into())].into();
        TOOL.run(text, &p, &Env::default())
    }

    #[test]
    fn matches_and_replaces() {
        assert_eq!(go("a1b22", r"\d+", "").unwrap().text, "1\n22");
        assert_eq!(go("ada can", r"(\w+) (\w+)", "$2 $1").unwrap().text, "can ada");
        assert_eq!(go("fiyat 10₺", r"\d+(?=₺)", "").unwrap().text, "10");
        assert!(go("a", "(", "").is_err());
    }

    #[test]
    fn catastrophic_pattern_is_stopped() {
        let r = go(&"a".repeat(40), r"(?=a)(a+)+\1$b", "");
        assert!(r.is_err() || r.unwrap().text.is_empty());
    }

    #[test]
    fn explain_never_panics() {
        let env = Env::default();
        for p in
            ["", "\\", "[", "[]", "[^", "(?<", "(?P<a", "a{", "a{2,", r"\p{", r"\pL+", "(?", "é+ü", "x*?"]
        {
            let c = Ctx { input: "", env: &env, params: Params::new() };
            explain(p, &c);
            let _ = go("deneme é", p, "");
        }
    }
}
