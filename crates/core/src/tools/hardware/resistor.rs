use crate::*;

pub const TOOL: Tool = Tool {
    id: "resistor",
    pack: "hardware",
    category: Category::Hardware,
    name: t("Direnç renk kodu", "Resistor color code"),
    summary: t(
        "Değeri renk bantlarına, bantları değere çevirir (4 ve 5 bant).",
        "Turn a value into color bands, or bands into a value (4 and 5 band).",
    ),
    keywords: "direnç resistor renk band ohm color code e24 smd elektronik",
    input: Some(Input {
        label: t(
            "Değer (4k7) ya da renkler (sarı mor kırmızı altın)",
            "Value (4k7) or colors (yellow violet red gold)",
        ),
        example: same("4k7"),
    }),
    params: &[Param::select("bands", t("Bant sayısı", "Bands"), &[("4", same("4")), ("5", same("5"))], "4")],
    run,
};

/// Dizin = basamak değeri.
const COLORS: [(&str, &str, &str); 12] = [
    ("siyah", "black", "#1c1b1a"),
    ("kahverengi", "brown", "#7a4a24"),
    ("kırmızı", "red", "#d4382c"),
    ("turuncu", "orange", "#f08a24"),
    ("sarı", "yellow", "#f2cf1d"),
    ("yeşil", "green", "#2f9150"),
    ("mavi", "blue", "#2b62c4"),
    ("mor", "violet", "#8447b8"),
    ("gri", "gray", "#8d8d8d"),
    ("beyaz", "white", "#f7f7f5"),
    ("altın", "gold", "#c9a227"),
    ("gümüş", "silver", "#bfc3c7"),
];

fn tolerance(i: usize) -> Option<&'static str> {
    Some(match i {
        1 => "±1%",
        2 => "±2%",
        5 => "±0.5%",
        6 => "±0.25%",
        7 => "±0.1%",
        8 => "±0.05%",
        10 => "±5%",
        11 => "±10%",
        _ => return None,
    })
}

fn color(w: &str) -> Option<usize> {
    let w = match w {
        "purple" => "violet",
        "grey" => "gray",
        "kahve" => "kahverengi",
        "kirmizi" => "kırmızı",
        "sari" => "sarı",
        "yesil" => "yeşil",
        "altin" => "altın",
        "gumus" => "gümüş",
        w => w,
    };
    COLORS.iter().position(|c| c.0 == w || c.1 == w)
}

fn run(c: &Ctx) -> Res {
    let s = c.input.trim().to_lowercase();
    let words: Vec<_> = s.split([' ', ',', '-', '\n']).filter(|w| !w.is_empty()).collect();
    let (ohm, bands) = if words.len() >= 3 {
        let ids = words
            .iter()
            .map(|w| color(w).ok_or_else(|| format!("{w}: {}", c.t("bilinmeyen renk", "unknown color"))))
            .collect::<Result<Vec<_>, _>>()?;
        let digits = if ids.len() >= 5 { 3 } else { 2 };
        if ids.len() > 5 || ids[..digits].iter().any(|d| *d > 9) {
            return Err(c
                .t(
                    "3, 4 ya da 5 bant yaz; ilk bantlar rakam rengi olmalı.",
                    "Use 3, 4 or 5 bands; the first ones must be digit colors.",
                )
                .into());
        }
        let n = ids[..digits].iter().fold(0, |a, d| a * 10 + d) as f64;
        let mult = match ids[digits] {
            10 => 0.1,
            11 => 0.01,
            m => 10f64.powi(m as i32),
        };
        (n * mult, ids)
    } else {
        let ohm = util::si(c.input)
            .filter(|v| (0.1..1e11).contains(v))
            .ok_or(c.t("Değer anlaşılmadı. Örnek: 330, 4k7, 1M", "Value not understood. Try 330, 4k7, 1M"))?;
        let digits = if c.get("bands") == "5" { 3 } else { 2 };
        let mut e = ohm.log10().floor() as i32 - (digits - 1);
        let mut n = (ohm / 10f64.powi(e)).round() as usize;
        if n >= 10usize.pow(digits as u32) {
            n /= 10;
            e += 1;
        }
        let m = match e {
            -1 => 10,
            -2 => 11,
            0..=9 => e as usize,
            _ => {
                return Err(c
                    .t("Bu değer renk koduyla yazılamaz.", "This value cannot be written as bands.")
                    .into());
            }
        };
        let mut b = vec![];
        for p in (0..digits as u32).rev() {
            b.push(n / 10usize.pow(p) % 10);
        }
        b.push(m);
        b.push(if digits == 3 { 1 } else { 10 });
        (n as f64 * 10f64.powi(e), b)
    };

    let near =
        util::e24().min_by(|a, b| (a / ohm).ln().abs().total_cmp(&(b / ohm).ln().abs())).unwrap_or(ohm);
    let mut rows = vec![(c.t("Değer", "Value").into(), format!("{}Ω", util::eng(ohm)))];
    if bands.len() > 3 {
        let tol = tolerance(bands[bands.len() - 1])
            .ok_or(c.t("Son bant tolerans rengi değil.", "The last band is not a tolerance color."))?;
        rows.push((c.t("Tolerans", "Tolerance").into(), tol.into()));
    }
    let names: Vec<_> = bands.iter().map(|b| c.t(COLORS[*b].0, COLORS[*b].1)).collect();
    rows.push((c.t("Bantlar", "Bands").into(), names.join(" ")));
    if (near / ohm - 1.0).abs() > 0.001 && (1.0..=9.1e6).contains(&ohm) {
        rows.push((
            c.t("En yakın standart (E24)", "Nearest standard (E24)").into(),
            format!("{}Ω", util::eng(near)),
        ));
    }
    let mut out = Output::pairs("", rows);
    out.blocks.insert(
        0,
        Block::Swatches {
            title: String::new(),
            colors: bands.iter().zip(names).map(|(b, n)| (COLORS[*b].2.into(), n.into())).collect(),
        },
    );
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_ways() {
        let go = |s: &str, b: &str| TOOL.run(s, &[("bands".into(), b.into())].into(), &Env::default());
        assert!(go("4k7", "4").unwrap().text.contains("yellow violet red gold"));
        assert!(go("sarı mor kırmızı altın", "4").unwrap().text.contains("4.7 kΩ"));
        assert!(go("brown black black brown brown", "4").unwrap().text.contains("1 kΩ"));
        assert!(go("10k", "5").unwrap().text.contains("brown black black red brown"));
        assert!(go("9.99k", "4").unwrap().text.contains("10 kΩ"));
        for bad in ["", "abc", "0", "1e99", "red red pink gold", "gold red red red"] {
            assert!(go(bad, "4").is_err(), "{bad}");
        }
    }
}
