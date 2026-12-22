//! Araç zinciri: `codec mode=decode | json indent=2`
//!
//! Aynı yazım CLI'da, API'de, MCP'de ve web bağlantılarında kullanılır.

use crate::{Env, Lang, Output, Params, find, t};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub tool: String,
    #[serde(default)]
    pub params: Params,
}

pub const MAX_STEPS: usize = 20;

pub fn parse(expr: &str, lang: Lang) -> Result<Vec<Step>, String> {
    let mut steps = vec![];
    for words in split(expr).ok_or(t("Kapanmamış tırnak.", "Unclosed quote.").get(lang))? {
        let mut words = words.into_iter();
        let tool = words.next().ok_or(t("Boş adım.", "Empty step.").get(lang))?;
        let params = words
            .map(|w| match w.split_once('=') {
                Some((k, v)) => Ok((k.to_string(), v.to_string())),
                None => Err(format!("{w}: {}", t("ad=değer bekleniyordu", "expected name=value").get(lang))),
            })
            .collect::<Result<_, _>>()?;
        steps.push(Step { tool, params });
    }
    Ok(steps)
}

/// `|` ile adımlara, boşlukla kelimelere böler; çift tırnak ve `\` kaçışını tanır.
fn split(expr: &str) -> Option<Vec<Vec<String>>> {
    let mut steps = vec![vec![]];
    let mut word: Option<String> = None;
    let mut quoted = false;
    let mut chars = expr.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                word.get_or_insert_default();
            }
            '\\' if quoted => {
                let c = match chars.next()? {
                    'n' => '\n',
                    't' => '\t',
                    c => c,
                };
                word.get_or_insert_default().push(c);
            }
            '|' if !quoted => {
                steps.last_mut()?.extend(word.take());
                steps.push(vec![]);
            }
            c if c.is_whitespace() && !quoted => steps.last_mut()?.extend(word.take()),
            c => word.get_or_insert_default().push(c),
        }
    }
    steps.last_mut()?.extend(word);
    (!quoted).then_some(steps)
}

/// Her adımın çıktısı bir sonrakinin girdisi olur; son adımın sonucu döner.
pub fn run(steps: &[Step], input: &str, env: &Env) -> Result<Output, String> {
    if steps.is_empty() || steps.len() > MAX_STEPS {
        return Err(t("Zincir 1–20 adım olmalı.", "A chain needs 1–20 steps.").get(env.lang).into());
    }
    let mut out = Output::text(input);
    for (i, step) in steps.iter().enumerate() {
        let tool = find(&step.tool).ok_or_else(|| {
            format!("{}: {}", step.tool, t("böyle bir araç yok", "no such tool").get(env.lang))
        })?;
        out = tool.run(&out.text, &step.params, env).map_err(|e| format!("{}. {}: {e}", i + 1, tool.id))?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quotes_and_pipes() {
        let s = parse(r#"regex pattern="a|b \"c\"" | json indent=2"#, Lang::En).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].params["pattern"], r#"a|b "c""#);
        assert_eq!(s[1].params["indent"], "2");
        assert!(parse("a | | b", Lang::En).is_err());
        assert!(parse("a x=\"", Lang::En).is_err());
        assert!(parse("", Lang::En).is_err());
    }

    #[test]
    fn output_flows_to_next_step() {
        let steps = parse("codec mode=decode | convert to=yaml", Lang::En).unwrap();
        let out = run(&steps, "eyJhIjoxfQ==", &Env::default()).unwrap();
        assert_eq!(out.text.trim(), "a: 1");
        let e = run(&steps, "%%", &Env::default()).unwrap_err();
        assert!(e.starts_with("1. codec:"), "{e}");
    }
}
