use super::number;
use crate::*;

pub const TOOL: Tool = Tool {
    id: "register",
    pack: "hardware",
    category: Category::Hardware,
    name: t("Register görselleştirici", "Register visualizer"),
    summary: t(
        "Register alanlarını çizer, değeri çözer; C ya da Rust kodunu yazar.",
        "Draw register fields, decode a value and generate C or Rust code.",
    ),
    keywords: "register bitfield mcu stm32 avr esp32 gömülü embedded mask maske datasheet hal",
    input: Some(Input {
        label: t("Alanlar: AD[üst:alt] açıklama", "Fields: NAME[hi:lo] description"),
        example: t(
            "EN[0] Birimi aç\nMODE[2:1] Çalışma kipi\nPRESC[7:4] Saat bölücü\nIRQ[15] Kesme izni\n",
            "EN[0] Enable the unit\nMODE[2:1] Operating mode\nPRESC[7:4] Clock prescaler\nIRQ[15] Interrupt enable\n",
        ),
    }),
    params: &[
        Param::text("name", t("Register adı", "Register name"), "TIM_CR1"),
        Param::text("value", t("Değer", "Value"), "0x8035"),
        Param::select(
            "width",
            t("Genişlik", "Width"),
            &[("8", same("8 bit")), ("16", same("16 bit")), ("32", same("32 bit"))],
            "16",
        ),
        Param::select("code", t("Kod", "Code"), &[("c", same("C")), ("rust", same("Rust"))], "c"),
    ],
    run,
};

struct Field {
    name: String,
    hi: u32,
    lo: u32,
    doc: String,
}

fn ident(s: &str) -> String {
    let n: String =
        s.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_uppercase() } else { '_' }).collect();
    if n.starts_with(|c: char| c.is_ascii_digit()) || n.is_empty() { format!("_{n}") } else { n }
}

fn parse(c: &Ctx, width: u32) -> Result<Vec<Field>, String> {
    let mut fields: Vec<Field> = vec![];
    for (i, line) in c.input.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        let err = |m: &str| format!("{} {}: {m}", c.t("Satır", "Line"), i + 1);
        let shape = c.t("AD[üst:alt] ya da AD[bit] bekleniyordu", "expected NAME[hi:lo] or NAME[bit]");
        let (name, rest) = line.split_once('[').ok_or(err(shape))?;
        let (range, doc) = rest.split_once(']').ok_or(err(shape))?;
        let (a, b) = range.split_once([':', '-']).unwrap_or((range, range));
        let (Ok(a), Ok(b)) = (a.trim().parse::<u32>(), b.trim().parse::<u32>()) else {
            return Err(err(shape));
        };
        let f = Field {
            name: ident(name.trim()),
            hi: a.max(b),
            lo: a.min(b),
            doc: doc.trim().trim_start_matches([':', '-', ' ']).replace("*/", ""),
        };
        if f.hi >= width {
            return Err(err(&format!("{} > {width} bit", f.hi)));
        }
        if let Some(o) = fields.iter().find(|o| f.lo <= o.hi && o.lo <= f.hi || o.name == f.name) {
            return Err(err(&format!("{} / {}: {}", f.name, o.name, c.t("çakışıyor", "overlap"))));
        }
        fields.push(f);
    }
    if fields.is_empty() {
        return Err(c.t("En az bir alan yaz. Örnek: EN[0]", "Add at least one field, e.g. EN[0]").into());
    }
    fields.sort_by_key(|f| f.lo);
    Ok(fields)
}

fn run(c: &Ctx) -> Res {
    let width = c.num("width") as u32;
    let fields = parse(c, width)?;
    let value = number::parse(c.get("value"), width).ok_or_else(|| {
        format!("{} ({width} bit)", c.t("Değer geçersiz ya da sığmıyor", "Value is invalid or does not fit"))
    })?;
    let reg = ident(c.get("name"));
    let mask = |f: &Field| ((1u64 << (f.hi - f.lo + 1)) - 1) << f.lo;
    let digits = (width / 4) as usize;

    let mut code = String::new();
    if c.get("code") == "c" {
        code += &format!("/* {reg} */\n#include <stdint.h>\n\n");
        for f in &fields {
            if !f.doc.is_empty() {
                code += &format!("/* {} */\n", f.doc);
            }
            let p = format!("{reg}_{}", f.name);
            code += &format!("#define {p}_Pos  {}u\n#define {p}_Msk  (0x{:0digits$X}u)\n", f.lo, mask(f));
        }
        code += &format!(
            "\n#define {reg}_GET(reg, field)       (((reg) & {reg}_##field##_Msk) >> {reg}_##field##_Pos)\n\
             #define {reg}_SET(reg, field, val)  ((reg) = (uint{width}_t)(((reg) & ~{reg}_##field##_Msk) | \\\n    \
             (((uint{width}_t)(val) << {reg}_##field##_Pos) & {reg}_##field##_Msk)))\n"
        );
    } else {
        let ty: String = reg
            .split('_')
            .filter(|w| !w.is_empty())
            .map(|w| format!("{}{}", &w[..1], w[1..].to_lowercase()))
            .collect();
        let ty =
            if ty.starts_with(|c: char| c.is_ascii_digit()) || ty.is_empty() { format!("R{ty}") } else { ty };
        code += &format!(
            "#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]\npub struct {ty}(pub u{width});\n\nimpl {ty} {{\n"
        );
        for f in &fields {
            let (n, m, lo) = (f.name.to_lowercase(), mask(f), f.lo);
            let doc = if f.doc.is_empty() { String::new() } else { format!("    /// {}\n", f.doc) };
            code += &if f.hi == lo {
                format!(
                    "{doc}    pub const fn get_{n}(self) -> bool {{\n        self.0 & 0x{m:X} != 0\n    }}\n\
                     {doc}    pub const fn with_{n}(self, on: bool) -> Self {{\n        Self(self.0 & !0x{m:X} | (on as u{width}) << {lo})\n    }}\n"
                )
            } else {
                format!(
                    "{doc}    pub const fn get_{n}(self) -> u{width} {{\n        (self.0 & 0x{m:X}) >> {lo}\n    }}\n\
                     {doc}    pub const fn with_{n}(self, value: u{width}) -> Self {{\n        Self(self.0 & !0x{m:X} | value << {lo} & 0x{m:X})\n    }}\n"
                )
            };
        }
        code += "}\n";
    }

    let rows = fields
        .iter()
        .rev()
        .map(|f| {
            let v = (value & mask(f)) >> f.lo;
            let bits = if f.hi == f.lo { f.lo.to_string() } else { format!("{}:{}", f.hi, f.lo) };
            vec![f.name.clone(), bits, v.to_string(), format!("0x{v:X}"), f.doc.clone()]
        })
        .collect();
    let head =
        [("Alan", "Field"), ("Bit", "Bits"), ("Değer", "Value"), ("Hex", "Hex"), ("Açıklama", "Description")];
    Ok(Output::file(code, if c.get("code") == "c" { "h" } else { "rs" })
        .block(Block::Bits {
            width,
            value: format!("0x{value:0digits$X}"),
            bind: "value".into(),
            fields: fields.iter().map(|f| BitField { name: f.name.clone(), hi: f.hi, lo: f.lo }).collect(),
        })
        .block(Block::Table {
            title: c.t("Alan değerleri", "Field values").into(),
            head: head.map(|h| c.t(h.0, h.1).into()).into(),
            rows,
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_and_generates() {
        let go = |s: &str, code: &str| TOOL.run(s, &[("code".into(), code.into())].into(), &Env::default());
        let ex = TOOL.input.unwrap().example.tr;
        let c = go(ex, "c").unwrap();
        assert!(c.text.contains("TIM_CR1_PRESC_Msk  (0x00F0u)"), "{}", c.text);
        assert!(serde_json::to_string(&c).unwrap().contains(r#"["PRESC","7:4","3","0x3""#));
        assert!(go(ex, "rust").unwrap().text.contains("pub struct TimCr1(pub u16);"));
        for bad in ["", "EN", "EN[0", "EN[x]", "EN[99]", "A[3:0]\nB[2]", "A[0]\nA[1]"] {
            assert!(go(bad, "c").is_err(), "{bad}");
        }
        let full = [("width".into(), "32".into())].into();
        assert!(TOOL.run("ALL[31:0]", &full, &Env::default()).is_ok());
    }
}
