use crate::*;

pub const TOOL: Tool = Tool {
    id: "timestamp",
    pack: "encode",
    category: Category::Encode,
    name: t("Unix zamanı çevirici", "Unix timestamp converter"),
    summary: t(
        "Unix zamanı ile okunur tarih arasında çevirir; birimi kendisi anlar.",
        "Convert Unix time to dates and back; detects the unit.",
    ),
    keywords: "unix epoch timestamp zaman tarih iso8601 date time saat dilimi",
    input: Some(Input {
        label: t("Unix zamanı ya da tarih (boşsa: şimdi)", "Unix time or date (empty: now)"),
        example: same("1767225600"),
    }),
    params: &[Param::text("zone", t("Saat dilimi", "Time zone"), "+03:00")],
    run,
};

fn run(c: &Ctx) -> Res {
    let s = c.input.trim();
    let bad = c.t(
        "Anlaşılmadı. Örnek: 1767225600 ya da 2026-01-01 12:00",
        "Not understood. Try 1767225600 or 2026-01-01 12:00",
    );
    let zone = util::offset(c.get("zone"))
        .ok_or(c.t("Saat dilimi +03:00 gibi olmalı.", "Time zone should look like +03:00."))?;
    let ms = if s.is_empty() {
        c.env.now_ms
    } else if let Ok(n) = s.parse::<i64>() {
        match n.unsigned_abs() {
            a if a < 100_000_000_000 => n * 1000,
            a if a < 100_000_000_000_000 => n,
            a if a < 100_000_000_000_000_000 => n / 1000,
            _ => n / 1_000_000,
        }
    } else {
        date(s, zone).ok_or(bad)?
    };
    let secs = ms.div_euclid(1000);
    let diff = secs - c.env.now_ms.div_euclid(1000);
    let ago = {
        let a = diff.unsigned_abs();
        let (n, tr, en) = match a {
            0..60 => (a, "saniye", "seconds"),
            60..3600 => (a / 60, "dakika", "minutes"),
            3600..86_400 => (a / 3600, "saat", "hours"),
            86_400..31_557_600 => (a / 86_400, "gün", "days"),
            _ => (a / 31_557_600, "yıl", "years"),
        };
        format!(
            "{n} {} {}",
            c.t(tr, en),
            if diff < 0 { c.t("önce", "ago") } else { c.t("sonra", "from now") }
        )
    };
    let day = util::weekday((secs + zone * 60).div_euclid(86_400)) as usize;
    let names = [
        ("Pazar", "Sunday"),
        ("Pazartesi", "Monday"),
        ("Salı", "Tuesday"),
        ("Çarşamba", "Wednesday"),
        ("Perşembe", "Thursday"),
        ("Cuma", "Friday"),
        ("Cumartesi", "Saturday"),
    ];
    Ok(Output::pairs(
        "",
        vec![
            (c.t("Yerel", "Local").into(), util::iso(secs, zone)),
            ("UTC".into(), util::iso(secs, 0)),
            (c.t("Gün", "Day").into(), c.t(names[day].0, names[day].1).into()),
            (c.t("Şu ana göre", "Relative").into(), ago),
            (c.t("Saniye", "Seconds").into(), secs.to_string()),
            (c.t("Milisaniye", "Milliseconds").into(), ms.to_string()),
        ],
    ))
}

/// `2026-01-01`, `2026-01-01 12:30`, `2026-01-01T12:30:05.123+03:00`
fn date(s: &str, zone: i64) -> Option<i64> {
    let (d, rest) = s.split_at_checked(10)?;
    let mut d = d.split('-');
    let (y, m, day) = (d.next()?.parse().ok()?, d.next()?.parse().ok()?, d.next()?.parse().ok()?);
    let days = util::days(y, m, day);
    if util::civil(days) != (y, m, day) {
        return None;
    }
    let rest = rest.trim_start_matches(['T', 't', ' ']);
    let cut = rest.find(['Z', 'z', '+', '-']).unwrap_or(rest.len());
    let (time, off) = rest.split_at(cut);
    let off = if off.is_empty() { zone } else { util::offset(off)? };
    let mut ms = 0;
    if !time.trim().is_empty() {
        let mut p = time.trim().split(':');
        let h: i64 = p.next()?.parse().ok()?;
        let min: i64 = p.next()?.parse().ok()?;
        let sec: f64 = p.next().unwrap_or("0").parse().ok()?;
        if !(0..24).contains(&h) || !(0..60).contains(&min) || !(0.0..61.0).contains(&sec) {
            return None;
        }
        ms = (h * 3600 + min * 60) * 1000 + (sec * 1000.0).round() as i64;
    }
    Some((days * 86_400 - off * 60) * 1000 + ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_directions() {
        let go = |s: &str| TOOL.run(s, &Params::new(), &Env::default());
        assert!(go("1767225600").unwrap().text.contains("UTC: 2026-01-01T00:00:00Z"));
        assert!(go("1767225600123").unwrap().text.contains("1767225600123"));
        assert!(go("2026-01-01T00:00:00Z").unwrap().text.contains("1767225600\n"));
        assert!(go("2026-01-01 03:00").unwrap().text.contains("1767225600\n"));
        for bad in ["2026-02-30", "dün", "2026-01-01T99:00", "üüüüüüüüü", "9223372036854775807x"] {
            assert!(go(bad).is_err(), "{bad}");
        }
        go("-9223372036854775808").unwrap();
    }
}
