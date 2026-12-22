use crate::*;

pub const TOOL: Tool = Tool {
    id: "cron",
    pack: "ops",
    category: Category::Ops,
    name: t("Cron açıklayıcı", "Cron explainer"),
    summary: t(
        "Cron ifadesini okunur hale getirir, sıradaki çalışma zamanlarını listeler.",
        "Read a cron expression in plain words and see the next runs.",
    ),
    keywords: "cron crontab zamanlama schedule görev job next run",
    input: Some(Input { label: t("Cron ifadesi", "Cron expression"), example: same("30 9 * * 1-5") }),
    params: &[Param::text("zone", t("Saat dilimi", "Time zone"), "+03:00")],
    run,
};

const MONTHS: [&str; 12] =
    ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
const DAYS: [&str; 7] = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];

/// Alanın kapsadığı değerler, bit kümesi olarak.
fn field(s: &str, min: u32, max: u32, names: &[&str]) -> Option<u64> {
    let value = |s: &str| {
        let l = s.to_ascii_lowercase();
        let v = names.iter().position(|n| *n == l).map(|i| i as u32 + min).or_else(|| s.parse().ok())?;
        (min..=max).contains(&v).then_some(v)
    };
    let mut set = 0;
    for part in s.split(',') {
        let (range, step) = part.split_once('/').map_or((part, None), |(r, s)| (r, Some(s)));
        let step_n: u32 = step.map_or(Some(1), |s| s.parse().ok()).filter(|s| *s > 0)?;
        let (a, b) = match range {
            "*" => (min, max),
            r => match r.split_once('-') {
                Some((a, b)) => (value(a)?, value(b)?),
                None => (value(r)?, if step.is_some() { max } else { value(r)? }),
            },
        };
        if a > b {
            return None;
        }
        (a..=b).step_by(step_n as usize).for_each(|v| set |= 1u64 << v);
    }
    Some(set)
}

fn run(c: &Ctx) -> Res {
    let s = c.input.trim();
    let s = match s {
        "@hourly" => "0 * * * *",
        "@daily" | "@midnight" => "0 0 * * *",
        "@weekly" => "0 0 * * 0",
        "@monthly" => "0 0 1 * *",
        "@yearly" | "@annually" => "0 0 1 1 *",
        s => s,
    };
    let zone = util::offset(c.get("zone"))
        .ok_or(c.t("Saat dilimi +03:00 gibi olmalı.", "Time zone should look like +03:00."))?;
    let f: Vec<_> = s.split_whitespace().collect();
    if f.len() != 5 {
        return Err(format!(
            "{} {}.",
            c.t(
                "Beş alan gerekir (dakika saat gün ay haftanın-günü); bulunan:",
                "Five fields needed (minute hour day month weekday); found"
            ),
            f.len()
        ));
    }
    let labels = [
        (c.t("Dakika", "Minute"), 0, 59),
        (c.t("Saat", "Hour"), 0, 23),
        (c.t("Ayın günü", "Day of month"), 1, 31),
        (c.t("Ay", "Month"), 1, 12),
        (c.t("Haftanın günü", "Day of week"), 0, 7),
    ];
    let mut sets = [0u64; 5];
    let mut rows = vec![];
    for (i, (label, min, max)) in labels.into_iter().enumerate() {
        let names: &[&str] = match i {
            3 => &MONTHS,
            4 => &DAYS,
            _ => &[],
        };
        let mut set = field(f[i], min, max, names)
            .ok_or_else(|| format!("{label}: {} ({min}–{max})", c.t("anlaşılmadı", "not understood")))?;
        if i == 4 {
            set = (set | set >> 7) & 0x7f; // 7 de pazardır.
        }
        sets[i] = set;
        rows.push((label.to_string(), words(c, i, f[i], set)));
    }

    // İki gün alanı da kısıtlıysa cron "ya o ya bu" diye okur.
    let either = !f[2].starts_with('*') && !f[4].starts_with('*');
    let day_ok = |d: i64| {
        let (_, m, dom) = util::civil(d);
        let (a, b) = (sets[2] >> dom & 1 == 1, sets[4] >> util::weekday(d) & 1 == 1);
        sets[3] >> m & 1 == 1 && if either { a || b } else { a && b }
    };
    let start = c.env.now_ms.div_euclid(60_000) + 1 + zone;
    let mut runs = vec![];
    let today = start.div_euclid(1440);
    // 29 Şubat, 2100 çevresinde sekiz yıl arayla gelebilir.
    'search: for d in today..today + 366 * 9 {
        if !day_ok(d) {
            continue;
        }
        for min in 0..1440 {
            let at = d * 1440 + min;
            if at >= start && sets[1] >> (min / 60) & 1 == 1 && sets[0] >> (min % 60) & 1 == 1 {
                let day = util::weekday(d) as usize;
                let iso = util::iso((at - zone) * 60, zone);
                runs.push(vec![
                    c.t(DAY_NAMES[day].0, DAY_NAMES[day].1).to_string(),
                    iso[..16].replace('T', " "),
                ]);
                if runs.len() == 5 {
                    break 'search;
                }
            }
        }
    }
    let mut out = Output::pairs(c.t("Ne zaman çalışır", "When it runs"), rows);
    if runs.is_empty() {
        out.blocks.push(Block::Notes {
            title: String::new(),
            items: vec![Note {
                level: "error",
                line: None,
                text: c.t("Bu ifade hiçbir zaman çalışmaz.", "This expression never fires.").into(),
            }],
        });
    } else {
        out.text += &format!(
            "\n\n{}:\n{}",
            c.t("Sıradakiler", "Next runs"),
            runs.iter().map(|r| r[1].as_str()).collect::<Vec<_>>().join("\n")
        );
        out.blocks.push(Block::Table {
            title: c.t("Sıradaki 5 çalışma", "Next 5 runs").into(),
            head: vec![c.t("Gün", "Day").into(), c.t("Zaman", "Time").into()],
            rows: runs,
        });
    }
    if either {
        out.blocks.push(Block::Notes {
            title: String::new(),
            items: vec![Note {
                level: "warn",
                line: None,
                text: c.t("Ayın günü ve haftanın günü birlikte verilmiş: cron ikisinden biri tutunca çalışır, ikisi birden aranmaz.", "Both day fields are set: cron fires when either one matches, not both.").into(),
            }],
        });
    }
    Ok(out)
}

const DAY_NAMES: [(&str, &str); 7] = [
    ("Pazar", "Sunday"),
    ("Pazartesi", "Monday"),
    ("Salı", "Tuesday"),
    ("Çarşamba", "Wednesday"),
    ("Perşembe", "Thursday"),
    ("Cuma", "Friday"),
    ("Cumartesi", "Saturday"),
];
const MONTH_NAMES: [(&str, &str); 12] = [
    ("Ocak", "January"),
    ("Şubat", "February"),
    ("Mart", "March"),
    ("Nisan", "April"),
    ("Mayıs", "May"),
    ("Haziran", "June"),
    ("Temmuz", "July"),
    ("Ağustos", "August"),
    ("Eylül", "September"),
    ("Ekim", "October"),
    ("Kasım", "November"),
    ("Aralık", "December"),
];

fn words(c: &Ctx, i: usize, raw: &str, set: u64) -> String {
    if raw == "*" {
        return c.t("her değer", "every value").into();
    }
    if let Some(n) = raw.strip_prefix("*/").filter(|n| *n != "1") {
        return match c.env.lang {
            Lang::Tr => format!("her {n} birimde bir"),
            Lang::En => format!("every {n} units"),
        };
    }
    (0..64u32)
        .filter(|v| set >> v & 1 == 1)
        .map(|v| match i {
            3 => c.t(MONTH_NAMES[v as usize - 1].0, MONTH_NAMES[v as usize - 1].1).to_string(),
            4 => c.t(DAY_NAMES[v as usize].0, DAY_NAMES[v as usize].1).to_string(),
            _ => v.to_string(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn go(s: &str) -> Res {
        // 2026-01-01 00:00 UTC, perşembe
        let env = Env { now_ms: 1_767_225_600_000, ..Default::default() };
        TOOL.run(s, &[("zone".into(), "Z".into())].into(), &env)
    }

    #[test]
    fn next_runs() {
        assert!(
            go("30 9 * * 1-5").unwrap().text.contains("2026-01-01 09:30\n2026-01-02 09:30\n2026-01-05 09:30")
        );
        assert!(go("0 0 29 2 *").unwrap().text.contains("2028-02-29 00:00"));
        assert!(go("0 0 1 * SUN").unwrap().text.contains("2026-01-04 00:00"));
        assert!(go("*/20 * * * *").unwrap().text.contains("2026-01-01 00:20\n2026-01-01 00:40"));
        assert!(go("0 0 * * 7").unwrap().text.contains("Sunday"));
        assert!(serde_json::to_string(&go("0 0 31 2 *").unwrap()).unwrap().contains("never"));
        for bad in ["", "* * * *", "60 * * * *", "*/0 * * * *", "5-1 * * * *", "a * * * *", "* * 0 * *"] {
            assert!(go(bad).is_err(), "{bad}");
        }
    }
}
