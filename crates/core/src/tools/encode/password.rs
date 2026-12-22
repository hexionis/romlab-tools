use crate::*;

pub const TOOL: Tool = Tool {
    id: "password",
    pack: "encode",
    category: Category::Encode,
    name: t("Parola ve anahtar üretici", "Password & key generator"),
    summary: t(
        "Güçlü parola ya da API anahtarı üretir; web'de cihazından çıkmaz.",
        "Strong passwords and API keys; on the web they never leave your device.",
    ),
    keywords: "password parola şifre secret key anahtar token random rastgele api",
    input: None,
    params: &[
        Param::number("length", t("Uzunluk", "Length"), 8.0, 256.0, "24"),
        Param::select(
            "charset",
            t("Karakterler", "Characters"),
            &[
                ("full", t("Harf, rakam, sembol", "Letters, digits, symbols")),
                ("alnum", t("Harf ve rakam", "Letters and digits")),
                ("easy", t("Okuması kolay", "Easy to read")),
                ("hex", same("Hex")),
            ],
            "full",
        ),
        Param::number("count", t("Adet", "Count"), 1.0, 50.0, "3"),
    ],
    run,
};

/// Ana makineden gelen 32+ baytlık tohumdan kriptografik bayt akışı.
pub fn stream(c: &Ctx) -> Result<impl Iterator<Item = u8>, String> {
    if c.env.entropy.len() < 32 {
        return Err(c.t("Rastgelelik kaynağı yok.", "No entropy source available.").into());
    }
    let mut r = blake3::Hasher::new_derive_key("romlab-tools 2026 random stream")
        .update(&c.env.entropy)
        .finalize_xof();
    Ok(std::iter::from_fn(move || {
        let mut b = [0];
        r.fill(&mut b);
        Some(b[0])
    }))
}

fn run(c: &Ctx) -> Res {
    let set: &[u8] = match c.get("charset") {
        "alnum" => b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789",
        "easy" => b"ABCDEFGHJKMNPQRSTUVWXYZabcdefghjkmnpqrstuvwxyz23456789",
        "hex" => b"0123456789abcdef",
        _ => b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!#$%&*+-=?@^_~",
    };
    let len = c.num("length") as usize;
    // Mod alma yanlılığını önlemek için aralık dışındaki baytlar atılır.
    let limit = 256 - 256 % set.len();
    let mut bytes =
        stream(c)?.filter(|b| usize::from(*b) < limit).map(|b| set[usize::from(b) % set.len()] as char);
    let text = (0..c.num("count") as usize)
        .map(|_| bytes.by_ref().take(len).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n");
    let bits = len as f64 * (set.len() as f64).log2();
    Ok(Output::text(text).block(Block::Notes {
        title: String::new(),
        items: vec![Note {
            level: if bits >= 80.0 { "ok" } else { "warn" },
            line: None,
            text: format!(
                "{bits:.0} bit {}",
                c.t("rastgelelik (80 ve üstü güçlüdür)", "of entropy (80+ is strong)")
            ),
        }],
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates() {
        let env = Env { entropy: vec![1; 32], ..Default::default() };
        let out = TOOL.run("", &Params::new(), &env).unwrap().text;
        let l: Vec<_> = out.lines().collect();
        assert_eq!(l.len(), 3);
        assert!(l.iter().all(|p| p.len() == 24) && l[0] != l[1]);
        assert!(TOOL.run("", &Params::new(), &Env::default()).is_err());
    }
}
