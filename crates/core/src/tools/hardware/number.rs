use crate::*;

pub const TOOL: Tool = Tool {
    id: "number",
    pack: "hardware",
    category: Category::Hardware,
    name: t("Sayı tabanı ve bitler", "Number bases & bits"),
    summary: t(
        "Onluk, onaltılık, ikilik; işaretli değer ve float yorumu. Bitlere tıklayabilirsin.",
        "Decimal, hex, binary, signed and float views. Click the bits to flip them.",
    ),
    keywords: "hex binary octal decimal ikilik onaltılık bit two's complement float ieee754 endian taban",
    input: Some(Input { label: t("Sayı", "Number"), example: same("0x4048F5C3") }),
    params: &[Param::select(
        "width",
        t("Genişlik", "Width"),
        &[("8", same("8 bit")), ("16", same("16 bit")), ("32", same("32 bit")), ("64", same("64 bit"))],
        "32",
    )],
    run,
};

/// `0x1F`, `0b101`, `0o17`, `42`, `-1` (ikiye tümleyen).
pub fn parse(s: &str, width: u32) -> Option<u64> {
    let s = s.trim().replace(['_', ' '], "").to_ascii_lowercase();
    let (neg, s) = s.strip_prefix('-').map_or((false, s.as_str()), |r| (true, r));
    let v = match s.get(..2) {
        Some("0x") => u128::from_str_radix(&s[2..], 16),
        Some("0b") => u128::from_str_radix(&s[2..], 2),
        Some("0o") => u128::from_str_radix(&s[2..], 8),
        _ => s.parse(),
    }
    .ok()?;
    let max = 1u128 << width;
    if neg { (v <= max / 2).then(|| ((max - v) % max) as u64) } else { (v < max).then_some(v as u64) }
}

fn run(c: &Ctx) -> Res {
    let width = c.num("width") as u32;
    let v = parse(c.input, width).ok_or_else(|| {
        format!(
            "{} {width} bit. (42, 0x2A, 0b101010, -1)",
            c.t("Geçerli bir sayı değil ya da sığmıyor:", "Not a valid number or does not fit in")
        )
    })?;
    let shift = 64 - width;
    let hex = format!("0x{v:0w$X}", w = (width / 4) as usize);
    let bytes = &v.to_be_bytes()[(shift / 8) as usize..];
    let spaced =
        |it: &mut dyn Iterator<Item = &u8>| it.map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ");
    let mut rows = vec![
        (c.t("Onluk", "Decimal").into(), v.to_string()),
        (c.t("İşaretli", "Signed").into(), (((v << shift) as i64) >> shift).to_string()),
        (c.t("Onaltılık", "Hex").into(), hex.clone()),
        (c.t("Sekizlik", "Octal").into(), format!("0o{v:o}")),
        (c.t("İkilik", "Binary").into(), format!("0b{v:b}")),
        ("Big endian".into(), spaced(&mut bytes.iter())),
        ("Little endian".into(), spaced(&mut bytes.iter().rev())),
    ];
    match width {
        32 => rows.push(("float32".into(), f32::from_bits(v as u32).to_string())),
        64 => rows.push(("float64".into(), f64::from_bits(v).to_string())),
        _ => {}
    }
    let mut out = Output::pairs(c.t("Okunuşlar", "Readings"), rows);
    out.blocks.insert(0, Block::Bits { width, value: hex, bind: "input".into(), fields: vec![] });
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses() {
        assert_eq!(parse("-1", 8), Some(255));
        assert_eq!(parse("-128", 8), Some(128));
        assert_eq!(parse("-129", 8), None);
        assert_eq!(parse("256", 8), None);
        assert_eq!(parse("0xFFFF_FFFF_FFFF_FFFF", 64), Some(u64::MAX));
        assert_eq!(parse("-0", 32), Some(0));
        assert_eq!(parse("ü", 32), None);
        let o = TOOL.run("0x4048F5C3", &Params::new(), &Env::default()).unwrap().text;
        assert!(o.contains("3.14"), "{o}");
    }
}
