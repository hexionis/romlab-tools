use crate::*;

pub const TOOL: Tool = Tool {
    id: "voltage-divider",
    pack: "hardware",
    category: Category::Hardware,
    name: t("Gerilim bölücü", "Voltage divider"),
    summary: t(
        "İstediğin çıkış için satın alınabilir direnç çiftlerini bulur.",
        "Find real, purchasable resistor pairs for the output you need.",
    ),
    keywords: "gerilim bölücü voltage divider direnç resistor adc 3.3v 5v e24 elektronik",
    input: None,
    params: &[
        Param::text("vin", t("Giriş gerilimi (V)", "Input voltage (V)"), "5"),
        Param::text("vout", t("İstenen çıkış (V)", "Desired output (V)"), "3.3"),
        Param::text("total", t("Toplam direnç hedefi", "Target total resistance"), "20k"),
    ],
    run,
};

fn run(c: &Ctx) -> Res {
    let get = |k: &str| {
        util::si(c.get(k)).filter(|v| *v > 0.0).ok_or_else(|| {
            format!("{k}: {}", c.t("sıfırdan büyük bir sayı yaz", "enter a number above zero"))
        })
    };
    let (vin, vout, total) = (get("vin")?, get("vout")?, get("total")?);
    if vout >= vin {
        return Err(c.t("Çıkış girişten küçük olmalı.", "The output must be lower than the input.").into());
    }
    // R1 üstte, R2 altta: Vout = Vin · R2 / (R1 + R2)
    let mut best: Vec<(f64, f64, f64, f64)> = vec![];
    for r2 in util::e24() {
        for r1 in util::e24() {
            let sum = r1 + r2;
            if sum > total / 2.0 && sum < total * 2.0 {
                let v = vin * r2 / sum;
                let score = (v / vout - 1.0).abs() + (sum / total).ln().abs() * 0.002;
                best.push((score, r1, r2, v));
            }
        }
    }
    best.sort_by(|a, b| a.0.total_cmp(&b.0));
    best.truncate(5);
    let Some(&(_, r1, r2, v)) = best.first() else {
        return Err(c
            .t(
                "Bu toplam direnç için uygun çift yok (2 Ω – 18 MΩ dene).",
                "No pair fits that total (try 2 Ω – 18 MΩ).",
            )
            .into());
    };
    let i = vin / (r1 + r2);
    let rows = best
        .iter()
        .map(|(_, r1, r2, v)| {
            vec![
                format!("{}Ω", util::eng(*r1)),
                format!("{}Ω", util::eng(*r2)),
                format!("{} V", util::trim(*v, 3)),
                format!("{:+.2}%", (v / vout - 1.0) * 100.0),
            ]
        })
        .collect();
    Ok(Output::pairs(
        c.t("Öneri", "Suggestion"),
        vec![
            ("R1".into(), format!("{}Ω", util::eng(r1))),
            ("R2".into(), format!("{}Ω", util::eng(r2))),
            ("Vout".into(), format!("{} V", util::trim(v, 3))),
            (c.t("Boşta akım", "Idle current").into(), format!("{}A", util::eng(i))),
            (c.t("Harcanan güç", "Power").into(), format!("{}W", util::eng(vin * i))),
        ],
    )
    .block(Block::Table {
        title: c.t("Diğer çiftler (E24)", "Other pairs (E24)").into(),
        head: vec!["R1".into(), "R2".into(), "Vout".into(), c.t("Sapma", "Error").into()],
        rows,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_pairs() {
        let go = |vin: &str, vout: &str, total: &str| {
            TOOL.run(
                "",
                &[("vin".into(), vin.into()), ("vout".into(), vout.into()), ("total".into(), total.into())]
                    .into(),
                &Env::default(),
            )
        };
        let t = go("5", "3.3", "20k").unwrap().text;
        assert!(t.contains("Vout: 3.3 V") || t.contains("Vout: 3.29") || t.contains("Vout: 3.30"), "{t}");
        assert!(go("3", "5", "20k").is_err());
        assert!(go("5", "0", "20k").is_err());
        assert!(go("5", "3", "1n").is_err());
    }
}
