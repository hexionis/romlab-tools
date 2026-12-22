use crate::*;

pub const TOOL: Tool = Tool {
    id: "led-resistor",
    pack: "hardware",
    category: Category::Hardware,
    name: t("LED direnci", "LED resistor"),
    summary: t(
        "LED'i yakmadan sürmek için gereken direnci ve gücünü hesaplar.",
        "The series resistor, and its power rating, for driving an LED safely.",
    ),
    keywords: "led direnç resistor akım current seri forward voltage arduino elektronik",
    input: None,
    params: &[
        Param::text("supply", t("Besleme (V)", "Supply (V)"), "5"),
        Param::select(
            "color",
            t("LED rengi", "LED color"),
            &[
                ("red", t("Kırmızı · 1.8 V", "Red · 1.8 V")),
                ("yellow", t("Sarı · 2.0 V", "Yellow · 2.0 V")),
                ("green", t("Yeşil · 2.2 V", "Green · 2.2 V")),
                ("blue", t("Mavi · 3.1 V", "Blue · 3.1 V")),
                ("white", t("Beyaz · 3.1 V", "White · 3.1 V")),
                ("ir", t("Kızılötesi · 1.3 V", "Infrared · 1.3 V")),
            ],
            "red",
        ),
        Param::text("current", t("Akım", "Current"), "10mA"),
        Param::number("count", t("Seri LED sayısı", "LEDs in series"), 1.0, 50.0, "1"),
    ],
    run,
};

fn run(c: &Ctx) -> Res {
    let num = |k: &str| {
        util::si(c.get(k)).filter(|v| *v > 0.0).ok_or_else(|| {
            format!("{k}: {}", c.t("sıfırdan büyük bir sayı yaz", "enter a number above zero"))
        })
    };
    let (supply, mut amps) = (num("supply")?, num("current")?);
    // Birim yazılmadıysa mA kastedilmiştir: kimse 10 A'lik LED sürmez.
    if amps >= 1.0 {
        amps /= 1000.0;
    }
    let vf = match c.get("color") {
        "yellow" => 2.0,
        "green" => 2.2,
        "blue" | "white" => 3.1,
        "ir" => 1.3,
        _ => 1.8,
    };
    let drop = supply - vf * c.num("count").floor();
    if drop <= 0.0 {
        return Err(format!(
            "{} {} V.",
            c.t("Besleme yetmiyor; en az şu kadar gerekir:", "Supply too low; you need more than"),
            util::trim(supply - drop, 1)
        ));
    }
    let exact = drop / amps;
    // Akım istenenin üstüne çıkmasın diye bir üst standart değer seçilir.
    let r = util::e24().find(|r| *r >= exact * 0.999).ok_or(c.t(
        "Gereken direnç standart aralığın dışında.",
        "The required value is outside the standard range.",
    ))?;
    let i = drop / r;
    let p = drop * i;
    let rated = [0.125, 0.25, 0.5, 1.0, 2.0, 5.0].into_iter().find(|w| *w >= p * 2.0);
    Ok(Output::pairs(
        "",
        vec![
            (c.t("Direnç (E24)", "Resistor (E24)").into(), format!("{}Ω", util::eng(r))),
            (c.t("Tam hesap", "Exact value").into(), format!("{}Ω", util::eng(exact))),
            (c.t("Gerçek akım", "Actual current").into(), format!("{}A", util::eng(i))),
            (c.t("Dirençte harcanan", "Resistor dissipation").into(), format!("{}W", util::eng(p))),
            (
                c.t("Önerilen direnç gücü", "Suggested rating").into(),
                rated.map_or(
                    c.t("5 W üstü: LED sürücü kullan", "over 5 W: use an LED driver").into(),
                    |w| format!("{w} W"),
                ),
            ),
        ],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculates() {
        let go = |s: &str, i: &str| {
            TOOL.run("", &[("supply".into(), s.into()), ("current".into(), i.into())].into(), &Env::default())
        };
        let t = go("5", "10mA").unwrap().text;
        assert!(t.contains("330 Ω") && t.contains("320 Ω"), "{t}");
        assert_eq!(go("5", "10").unwrap().text, t);
        assert!(go("1.5", "10mA").is_err());
        assert!(go("5", "0").is_err());
    }
}
