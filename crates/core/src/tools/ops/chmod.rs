use crate::*;

pub const TOOL: Tool = Tool {
    id: "chmod",
    pack: "ops",
    category: Category::Ops,
    name: t("Dosya izinleri (chmod)", "File permissions (chmod)"),
    summary: t(
        "755 ile rwxr-xr-x arasında çevirir, kimin ne yapabildiğini söyler.",
        "Translate 755 to rwxr-xr-x and back, in plain words.",
    ),
    keywords: "chmod izin permission linux unix octal rwx dosya",
    input: Some(Input { label: t("İzin", "Mode"), example: same("755") }),
    params: &[],
    run,
};

fn parse(s: &str) -> Option<u32> {
    let s = s.trim();
    if (3..=4).contains(&s.len()) && s.bytes().all(|b| (b'0'..=b'7').contains(&b)) {
        return u32::from_str_radix(s, 8).ok();
    }
    let b = s.as_bytes();
    let b = if b.len() == 10 { &b[1..] } else { b };
    if b.len() != 9 {
        return None;
    }
    let mut m = 0;
    for (i, ch) in b.iter().enumerate() {
        let bit = 1 << (8 - i);
        let special = [0o4000, 0o2000, 0o1000][i / 3];
        let letter = if i / 3 == 2 { (b't', b'T') } else { (b's', b'S') };
        match (i % 3, ch) {
            (_, b'-') => {}
            (0, b'r') | (1, b'w') | (2, b'x') => m |= bit,
            (2, c) if *c == letter.0 => m |= bit | special,
            (2, c) if *c == letter.1 => m |= special,
            _ => return None,
        }
    }
    Some(m)
}

fn symbolic(m: u32) -> String {
    (0..9)
        .map(|i| {
            let on = m & (1 << (8 - i)) != 0;
            let special = i % 3 == 2 && m & [0o4000, 0o2000, 0o1000][i / 3] != 0;
            match (special, i / 3, on) {
                (true, 2, true) => 't',
                (true, 2, false) => 'T',
                (true, _, true) => 's',
                (true, _, false) => 'S',
                (_, _, true) => ['r', 'w', 'x'][i % 3],
                _ => '-',
            }
        })
        .collect()
}

fn run(c: &Ctx) -> Res {
    let m = parse(c.input).ok_or(c.t("755 ya da rwxr-xr-x gibi yaz.", "Write it like 755 or rwxr-xr-x."))?;
    let who = |shift: u32| {
        let w: Vec<_> =
            [(4, c.t("okur", "read")), (2, c.t("yazar", "write")), (1, c.t("çalıştırır", "execute"))]
                .iter()
                .filter(|(b, _)| m >> shift & b != 0)
                .map(|x| x.1)
                .collect();
        if w.is_empty() { c.t("hiçbir şey yapamaz", "nothing").to_string() } else { w.join(", ") }
    };
    let octal = if m > 0o777 { format!("{m:04o}") } else { format!("{m:03o}") };
    let mut out = Output::pairs(
        "",
        vec![
            (c.t("Sayısal", "Octal").into(), octal.clone()),
            (c.t("Sembolik", "Symbolic").into(), symbolic(m)),
            (c.t("Komut", "Command").into(), format!("chmod {octal} {}", c.t("dosya", "file"))),
            (c.t("Sahibi", "Owner").into(), who(6)),
            (c.t("Grubu", "Group").into(), who(3)),
            (c.t("Diğerleri", "Others").into(), who(0)),
        ],
    );
    if m & 0o002 != 0 {
        out = out.block(Block::Notes {
            title: String::new(),
            items: vec![Note {
                level: "warn",
                line: None,
                text: c
                    .t(
                        "Sunucudaki herkes bu dosyayı değiştirebilir.",
                        "Everyone on the machine can modify this file.",
                    )
                    .into(),
            }],
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_every_mode() {
        for m in 0..=0o7777 {
            assert_eq!(parse(&symbolic(m)), Some(m), "{m:o}");
        }
        assert_eq!(parse("-rwxr-xr-x"), Some(0o755));
        for bad in ["", "888", "rwx", "xwrxwrxwr", "ççççç"] {
            assert_eq!(parse(bad), None);
        }
    }
}
