//! `romlab` — sitedeki bütün araçlar, internetsiz, komut satırında.

use romlab_core::{Env, Input, Kind, Lang, Output, T, chain, detect, find, search, t, tools};
use std::io::{IsTerminal, Read, Write};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

fn main() -> ExitCode {
    let lang = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
        .map_or(Lang::En, |v| if v.starts_with("tr") { Lang::Tr } else { Lang::En });
    match run(std::env::args().skip(1).collect(), lang) {
        Ok(text) => {
            // `romlab ... | head` gibi kapanan borular hata sayılmaz.
            let mut out = std::io::stdout().lock();
            let _ = out.write_all(text.as_bytes());
            if !text.ends_with('\n') && !text.is_empty() {
                let _ = out.write_all(b"\n");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("romlab: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(mut args: Vec<String>, lang: Lang) -> Result<String, String> {
    let json = take(&mut args, "--json");
    let given = match args.iter().position(|a| a == "-i" || a == "--input") {
        Some(i) if i + 1 < args.len() => {
            let v = args.remove(i + 1);
            args.remove(i);
            Some(v)
        }
        Some(_) => return Err("-i <text>".into()),
        None => None,
    };
    let help = take(&mut args, "--help") | take(&mut args, "-h");
    let Some(cmd) = args.first().cloned() else { return Ok(usage(lang)) };
    let rest = &args[1..];
    let show = |out: Output| {
        if json { serde_json::to_string_pretty(&out).map_err(|e| e.to_string()) } else { Ok(out.text) }
    };
    match cmd.as_str() {
        "help" if rest.is_empty() => Ok(usage(lang)),
        "help" => describe(&rest[0], lang),
        "--version" | "-V" => Ok(format!("romlab {}", env!("CARGO_PKG_VERSION"))),
        "list" => {
            let found = if rest.is_empty() { tools().to_vec() } else { search(&rest.join(" ")) };
            Ok(found.iter().map(|t| format!("{:16} {}\n", t.id, t.summary.get(lang))).collect())
        }
        "detect" => {
            let input = read(given)?;
            Ok(detect::detect(&input, lang)
                .iter()
                .map(|s| {
                    let p: String = s.params.iter().map(|(k, v)| format!(" {k}={v}")).collect();
                    format!("{:20} romlab {}{p}\n", s.what, s.tool)
                })
                .collect())
        }
        "chain" => {
            let steps = chain::parse(&rest.join(" "), lang)?;
            let wants = steps.first().and_then(|s| find(&s.tool)).is_some_and(|t| t.input.is_some());
            let input = if wants || given.is_some() { read(given)? } else { String::new() };
            show(chain::run(&steps, &input, &env(lang)?)?)
        }
        id => {
            let tool = find(id).ok_or_else(|| {
                format!(
                    "{id}: {}",
                    t("böyle bir araç yok (romlab list)", "no such tool (romlab list)").get(lang)
                )
            })?;
            if help {
                return describe(id, lang);
            }
            let params = rest
                .iter()
                .map(|a| {
                    a.trim_start_matches("--")
                        .split_once('=')
                        .map(|(k, v)| (k.to_string(), v.to_string()))
                        .ok_or_else(|| format!("{a}: {}", t("ad=değer yaz", "use name=value").get(lang)))
                })
                .collect::<Result<_, _>>()?;
            // Örneği boş olan girdi isteğe bağlıdır (ör. uuid): boru yoksa bekleme.
            let input = match tool.input {
                Some(Input { example: T { en: "", .. }, .. })
                    if given.is_none() && std::io::stdin().is_terminal() =>
                {
                    String::new()
                }
                Some(_) => read(given)?,
                None => String::new(),
            };
            show(tool.run(&input, &params, &env(lang)?)?)
        }
    }
}

fn take(args: &mut Vec<String>, flag: &str) -> bool {
    let n = args.len();
    args.retain(|a| a != flag);
    args.len() != n
}

fn read(given: Option<String>) -> Result<String, String> {
    if let Some(s) = given {
        return Ok(s);
    }
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s).map_err(|e| e.to_string())?;
    // `echo x | romlab hash` kabuğun eklediği satır sonunu özetlemesin.
    if s.ends_with('\n') && s.matches('\n').count() == 1 {
        s.truncate(s.trim_end_matches(['\n', '\r']).len());
    }
    Ok(s)
}

fn env(lang: Lang) -> Result<Env, String> {
    let mut entropy = vec![0; 32];
    getrandom::fill(&mut entropy).map_err(|e| e.to_string())?;
    let now_ms = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    Ok(Env { now_ms, entropy, lang })
}

fn describe(id: &str, lang: Lang) -> Result<String, String> {
    let tool = find(id).ok_or(format!("{id}?"))?;
    let mut s = format!("{}\n{}\n", tool.name.get(lang), tool.summary.get(lang));
    if let Some(i) = tool.input {
        s += &format!("\n{}: {}\n", t("Girdi", "Input").get(lang), i.label.get(lang));
    }
    if !tool.params.is_empty() {
        s += &format!("\n{}:\n", t("Ayarlar", "Parameters").get(lang));
    }
    for p in tool.params {
        let kind = match p.kind {
            Kind::Select(o) => o.iter().map(|o| o.0).collect::<Vec<_>>().join("|"),
            Kind::Number { min, max } => format!("{min}–{max}"),
            Kind::Flag => "true|false".into(),
            _ => "…".into(),
        };
        let default = p.default.replace('\n', "\\n");
        s += &format!("  {}={kind}\n      {} [{default}]\n", p.id, p.label.get(lang));
    }
    Ok(s)
}

fn usage(lang: Lang) -> String {
    t(
        "romlab — geliştirici araçları, internetsiz\n\n\
         romlab list [kelime]               araçları listele\n\
         romlab help <araç>                 ayarlarını göster\n\
         romlab <araç> [ad=değer ...]       girdiyi borudan ya da -i ile ver\n\
         romlab chain '<araç> | <araç>'     araçları birbirine bağla\n\
         romlab detect                      girdinin ne olduğunu söyle\n\n\
         --json   sonucu bütün ayrıntısıyla ver\n\n\
         Örnek:\n  cat ayar.yaml | romlab convert to=toml\n  \
         romlab chain 'codec mode=decode | json | types lang=rust' -i eyJhIjoxfQ==\n",
        "romlab — developer tools, offline\n\n\
         romlab list [word]                 list tools\n\
         romlab help <tool>                 show its parameters\n\
         romlab <tool> [name=value ...]     pipe input in, or pass -i\n\
         romlab chain '<tool> | <tool>'     connect tools together\n\
         romlab detect                      tell what the input is\n\n\
         --json   print the full structured result\n\n\
         Examples:\n  cat config.yaml | romlab convert to=toml\n  \
         romlab chain 'codec mode=decode | json | types lang=rust' -i eyJhIjoxfQ==\n",
    )
    .get(lang)
    .into()
}
