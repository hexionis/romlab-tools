use crate::*;

pub const TOOL: Tool = Tool {
    id: "color",
    pack: "design",
    category: Category::Design,
    name: t("Renk ve kontrast", "Color & contrast"),
    summary: t(
        "HEX, RGB, HSL ve OKLCH çevirir; kontrastı ölçer, ton skalası üretir.",
        "Convert HEX, RGB, HSL and OKLCH, check contrast and build a tint scale.",
    ),
    keywords: "color renk hex rgb hsl oklch kontrast contrast wcag palet palette erişilebilirlik ton",
    input: Some(Input { label: t("Renk", "Color"), example: same("#f07a58") }),
    params: &[Param::text("against", t("Üstünde duracağı renk", "Background to test against"), "#1b4d41")],
    run,
};

type Rgb = [f64; 3];

fn parse(s: &str) -> Option<Rgb> {
    let s = s.trim().to_ascii_lowercase();
    let hex = s.strip_prefix('#').unwrap_or(&s);
    if matches!(hex.len(), 3 | 4 | 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        let full: String =
            if hex.len() < 6 { hex.chars().flat_map(|c| [c, c]).collect() } else { hex.into() };
        let b = util::unhex(&full[..6])?;
        return Some([0, 1, 2].map(|i| f64::from(b[i]) / 255.0));
    }
    let (name, rest) = s.split_once('(')?;
    let v: Vec<(f64, bool)> = rest
        .trim_end_matches(')')
        .split([',', ' ', '/'])
        .filter(|p| !p.is_empty())
        .map(|p| {
            let n = p.trim_end_matches('%').trim_end_matches("deg").parse::<f64>().ok()?;
            n.is_finite().then_some((n, p.ends_with('%')))
        })
        .collect::<Option<_>>()?;
    let [a, b, c, ..] = v[..] else { return None };
    match name.trim() {
        "rgb" | "rgba" => Some([a, b, c].map(|(n, p)| (n / if p { 100.0 } else { 255.0 }).clamp(0.0, 1.0))),
        "hsl" | "hsla" => Some(from_hsl(a.0, (b.0 / 100.0).clamp(0.0, 1.0), (c.0 / 100.0).clamp(0.0, 1.0))),
        "oklch" => Some(clip(
            if a.1 { a.0 / 100.0 } else { a.0 }.clamp(0.0, 1.0),
            (if b.1 { b.0 * 0.004 } else { b.0 }).clamp(0.0, 0.5),
            c.0,
        )),
        _ => None,
    }
}

fn from_hsl(h: f64, s: f64, l: f64) -> Rgb {
    let a = s * l.min(1.0 - l);
    [0.0, 8.0, 4.0].map(|n: f64| {
        let k = (n + h.rem_euclid(360.0) / 30.0) % 12.0;
        l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    })
}

fn to_hsl([r, g, b]: Rgb) -> (f64, f64, f64) {
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let (l, d) = ((max + min) / 2.0, max - min);
    if d < 1e-9 {
        return (0.0, 0.0, l);
    }
    let h = if max == r {
        (g - b) / d
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    ((h * 60.0).rem_euclid(360.0), d / (1.0 - (2.0 * l - 1.0).abs()), l)
}

fn linear(c: f64) -> f64 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn gamma(c: f64) -> f64 {
    if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

fn to_oklch(c: Rgb) -> (f64, f64, f64) {
    let [r, g, b] = c.map(linear);
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    let a = 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s;
    let bb = 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s;
    let chroma = a.hypot(bb);
    let hue = if chroma < 1e-4 { 0.0 } else { bb.atan2(a).to_degrees().rem_euclid(360.0) };
    (0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s, chroma, hue)
}

fn from_oklch(l: f64, c: f64, h: f64) -> Rgb {
    let (a, b) = (c * h.to_radians().cos(), c * h.to_radians().sin());
    let x = (l + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let y = (l - 0.1055613458 * a - 0.0638541728 * b).powi(3);
    let z = (l - 0.0894841775 * a - 1.2914855480 * b).powi(3);
    [
        4.0767416621 * x - 3.3077115913 * y + 0.2309699292 * z,
        -1.2684380046 * x + 2.6097574011 * y - 0.3413193965 * z,
        -0.0041960863 * x - 0.7034186147 * y + 1.7076147010 * z,
    ]
    .map(gamma)
}

/// Ekranın gösteremediği renklerde tonu ve açıklığı koruyup doygunluğu kısar.
fn clip(l: f64, c: f64, h: f64) -> Rgb {
    let ok = |v: &Rgb| v.iter().all(|x| (-0.001..=1.001).contains(x));
    let full = from_oklch(l, c, h);
    if ok(&full) {
        return full.map(|x| x.clamp(0.0, 1.0));
    }
    let (mut lo, mut hi) = (0.0, c);
    for _ in 0..24 {
        let mid = (lo + hi) / 2.0;
        if ok(&from_oklch(l, mid, h)) { lo = mid } else { hi = mid }
    }
    from_oklch(l, lo, h).map(|x| x.clamp(0.0, 1.0))
}

fn hex(c: Rgb) -> String {
    format!("#{}", util::hex(&c.map(|x| (x * 255.0).round() as u8)))
}

fn contrast(a: Rgb, b: Rgb) -> f64 {
    let y = |c: Rgb| {
        let [r, g, b] = c.map(linear);
        0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
    };
    let (a, b) = (y(a), y(b));
    a.max(b) / a.min(b)
}

fn run(c: &Ctx) -> Res {
    let bad = c.t(
        "Renk anlaşılmadı. Örnek: #f07a58, rgb(240 122 88), oklch(0.7 0.15 40)",
        "Color not understood. Try #f07a58, rgb(240 122 88), oklch(0.7 0.15 40)",
    );
    let rgb = parse(c.input).ok_or(bad)?;
    let bg = parse(c.get("against")).ok_or(bad)?;
    let (h, s, l) = to_hsl(rgb);
    let (ol, oc, oh) = to_oklch(rgb);
    let [r, g, b] = rgb.map(|x| (x * 255.0).round());
    let ratio = contrast(rgb, bg);
    // Aşağı yuvarlanır: 4.499 "4.50" görünüp geçmiş sayılmasın.
    let shown = format!("{:.2}:1", (ratio * 100.0).floor() / 100.0);
    let (level, text) = if ratio >= 7.0 {
        ("ok", c.t("her boyda yazı rahat okunur (AAA)", "comfortable at any size (AAA)"))
    } else if ratio >= 4.5 {
        ("ok", c.t("yazı için yeterli (AA)", "fine for text (AA)"))
    } else if ratio >= 3.0 {
        (
            "warn",
            c.t("yalnızca büyük başlık ve simge için yeterli", "only enough for large headings and icons"),
        )
    } else {
        (
            "error",
            c.t("okunmaz; daha açık ya da koyu bir ton seç", "unreadable; pick a lighter or darker shade"),
        )
    };
    let scale = [0.97, 0.93, 0.86, 0.77, 0.68, 0.59, 0.50, 0.41, 0.32, 0.23]
        .into_iter()
        .zip(["50", "100", "200", "300", "400", "500", "600", "700", "800", "900"])
        .map(|(l, n)| {
            // Uçlara doğru doygunluk azalır, yoksa tonlar çiğ durur.
            let fade = 1.0 - ((l - 0.62f64).abs() / 0.40).powi(2) * 0.75;
            (hex(clip(l, oc * fade, oh)), n.to_string())
        })
        .collect::<Vec<_>>();
    let mut out = Output::pairs(
        c.t("Yazımlar", "Notations"),
        vec![
            ("HEX".into(), hex(rgb)),
            ("RGB".into(), format!("rgb({r} {g} {b})")),
            ("HSL".into(), format!("hsl({h:.0} {:.0}% {:.0}%)", s * 100.0, l * 100.0)),
            (
                "OKLCH".into(),
                format!("oklch({} {} {})", util::trim(ol, 3), util::trim(oc, 3), util::trim(oh, 1)),
            ),
        ],
    );
    out.text = hex(rgb);
    out.blocks.insert(
        0,
        Block::Swatches { title: String::new(), colors: vec![(hex(rgb), hex(rgb)), (hex(bg), hex(bg))] },
    );
    Ok(out
        .block(Block::Notes {
            title: format!("{}: {shown}", c.t("Kontrast", "Contrast")),
            items: vec![Note { level, line: None, text: text.into() }],
        })
        .block(Block::Swatches { title: c.t("Ton skalası", "Tint scale").into(), colors: scale }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        for h in ["#000000", "#ffffff", "#f07a58", "#1b4d41", "#0000ff", "#808080"] {
            let c = parse(h).unwrap();
            let (l, a, b) = to_oklch(c);
            assert_eq!(hex(clip(l, a, b)), h);
            let (x, y, z) = to_hsl(c);
            assert_eq!(hex(from_hsl(x, y, z)), h);
        }
        assert_eq!(hex(parse("hsl(0, 100%, 50%)").unwrap()), "#ff0000");
        assert_eq!(hex(parse("rgb(240 122 88 / 50%)").unwrap()), "#f07a58");
        assert!((contrast([0.0; 3], [1.0; 3]) - 21.0).abs() < 0.01);
        for bad in ["", "#ggg", "rgb(1 2)", "rgb(a b c)", "ü", "#üü", "hsl(nan 1 1)"] {
            assert!(parse(bad).is_none(), "{bad}");
        }
    }
}
