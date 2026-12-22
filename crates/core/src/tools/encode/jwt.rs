use crate::*;
use serde_json::Value;

pub const TOOL: Tool = Tool {
    id: "jwt",
    pack: "encode",
    category: Category::Encode,
    name: t("JWT okuyucu", "JWT decoder"),
    summary: t(
        "Token'ın içini ve süresinin dolup dolmadığını gösterir. İmzayı doğrulamaz.",
        "See what is inside a token and whether it expired. Does not verify signatures.",
    ),
    keywords: "jwt json web token bearer auth oauth kimlik claims",
    input: Some(Input {
        label: same("JWT"),
        example: same(
            "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiI0MiIsIm5hbWUiOiJBZGEiLCJyb2xlIjoiYWRtaW4iLCJpYXQiOjE3NjcyMjU2MDAsImV4cCI6MTc2NzIyOTIwMH0.3q2-7wAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        ),
    }),
    params: &[],
    run,
};

fn run(c: &Ctx) -> Res {
    let s = c.input.trim();
    let s = s.strip_prefix("Bearer ").unwrap_or(s);
    let bad = c.t("Bu bir JWT değil (üç bölüm bekleniyordu).", "Not a JWT (expected three parts).");
    let parts: Vec<_> = s.split('.').collect();
    let [head, body, sig] = parts[..] else { return Err(bad.into()) };
    let json = |p: &str| -> Result<Value, String> {
        serde_json::from_slice(&util::unbase64(p).ok_or(bad)?).map_err(|_| bad.to_string())
    };
    let (head, body) = (json(head)?, json(body)?);

    let mut notes = vec![];
    let now = c.env.now_ms / 1000;
    let mut note = |level, text: String| notes.push(Note { level, line: None, text });
    let time = |k: &str| body[k].as_f64().map(|f| f as i64).filter(|s| s.abs() < 1 << 40);
    match time("exp") {
        Some(exp) if exp <= now => {
            note("error", format!("{} {}", c.t("Süresi dolmuş:", "Expired:"), util::iso(exp, 0)))
        }
        Some(exp) => note(
            "ok",
            format!(
                "{} {} ({} {})",
                c.t("Geçerlilik sonu:", "Expires:"),
                util::iso(exp, 0),
                (exp - now) / 60,
                c.t("dakika kaldı", "minutes left")
            ),
        ),
        None => note(
            "warn",
            c.t(
                "Son kullanma tarihi (exp) yok; token hiç eskimiyor.",
                "No expiry (exp); this token never ages out.",
            )
            .into(),
        ),
    }
    if let Some(iat) = time("iat") {
        note("info", format!("{} {}", c.t("Oluşturulma:", "Issued:"), util::iso(iat, 0)));
    }
    if head["alg"].as_str().is_none_or(|a| a.eq_ignore_ascii_case("none")) || sig.is_empty() {
        note("error", c.t("İmza yok: içeriğine güvenme.", "Unsigned: do not trust its contents.").into());
    }
    let text = serde_json::to_string_pretty(&body).unwrap_or_default();
    let rows = head
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, v)| (k.clone(), v.as_str().map(String::from).unwrap_or_else(|| v.to_string())));
    Ok(Output::file(text, "json")
        .block(Block::Notes { title: c.t("Durum", "Status").into(), items: notes })
        .block(Block::Pairs { title: c.t("Başlık", "Header").into(), rows: rows.collect() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_claims() {
        let env = Env { now_ms: 1_800_000_000_000, ..Default::default() };
        let out = TOOL.run(TOOL.input.unwrap().example.tr, &Params::new(), &env).unwrap();
        assert!(out.text.contains("\"name\": \"Ada\""));
        assert!(serde_json::to_string(&out).unwrap().contains("Expired"));
        for bad in ["", "a.b.c", "eyJ.eyJ.", "ü.ü.ü"] {
            assert!(TOOL.run(bad, &Params::new(), &env).is_err());
        }
    }
}
