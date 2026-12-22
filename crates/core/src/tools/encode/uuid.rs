use super::password::stream;
use crate::*;

pub const TOOL: Tool = Tool {
    id: "uuid",
    pack: "encode",
    category: Category::Encode,
    name: t("UUID üretici", "UUID generator"),
    summary: t(
        "v4 ve sıralanabilir v7 üretir; verilen UUID'yi okur.",
        "Generate v4 or sortable v7 IDs, or inspect an existing one.",
    ),
    keywords: "uuid guid v4 v7 id kimlik benzersiz random rastgele",
    input: Some(Input {
        label: t("İncelenecek UUID (boşsa üretir)", "UUID to inspect (leave empty to generate)"),
        example: same(""),
    }),
    params: &[
        Param::select("version", t("Sürüm", "Version"), &[("7", same("v7")), ("4", same("v4"))], "7"),
        Param::number("count", t("Adet", "Count"), 1.0, 100.0, "5"),
    ],
    run,
};

fn run(c: &Ctx) -> Res {
    if !c.input.trim().is_empty() {
        return inspect(c);
    }
    let v7 = c.get("version") == "7";
    let mut rnd = stream(c)?;
    let ids: Vec<String> = (0..c.num("count") as u64)
        .map(|i| {
            let mut b: [u8; 16] = std::array::from_fn(|_| rnd.next().expect("sonsuz akış"));
            if v7 {
                b[..6].copy_from_slice(&(c.env.now_ms as u64).to_be_bytes()[2..]);
                // Aynı milisaniyede üretilenler de sıralı kalsın (RFC 9562, sayaç).
                let counter = (i << 4) as u16 | u16::from(b[7] & 15);
                b[6..8].copy_from_slice(&counter.to_be_bytes());
            }
            b[6] = b[6] & 0x0f | if v7 { 0x70 } else { 0x40 };
            b[8] = b[8] & 0x3f | 0x80;
            let h = util::hex(&b);
            format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
        })
        .collect();
    Ok(Output::text(ids.join("\n")))
}

fn inspect(c: &Ctx) -> Res {
    let s: String = c.input.trim().trim_matches(['{', '}']).replace("urn:uuid:", "").replace('-', "");
    let b = util::unhex(&s).filter(|b| b.len() == 16).ok_or(c.t("Bu bir UUID değil.", "Not a UUID."))?;
    let version = b[6] >> 4;
    let mut rows = vec![
        (c.t("Sürüm", "Version").into(), format!("v{version}")),
        (c.t("Baytlar", "Bytes").into(), util::hex(&b)),
    ];
    if version == 7 {
        let ms = b[..6].iter().fold(0i64, |a, x| a << 8 | i64::from(*x));
        rows.insert(1, (c.t("Oluşturulma", "Created").into(), util::iso(ms / 1000, 0)));
    }
    Ok(Output::pairs("UUID", rows))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v7_is_sorted_and_readable() {
        let env = Env { now_ms: 1_700_000_000_123, entropy: vec![9; 32], ..Default::default() };
        let out = TOOL.run("", &[("count".into(), "100".into())].into(), &env).unwrap().text;
        let ids: Vec<_> = out.lines().collect();
        assert_eq!(ids.len(), 100);
        assert!(ids.is_sorted());
        assert!(ids.iter().all(|i| i.len() == 36 && &i[14..15] == "7"));
        let back = TOOL.run(ids[0], &Params::new(), &env).unwrap().text;
        assert!(back.contains("2023-11-14T22:13:20Z"), "{back}");
    }
}
