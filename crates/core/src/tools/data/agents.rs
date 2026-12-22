use crate::*;
use serde_json::Value;

pub const TOOL: Tool = Tool {
    id: "agents-md",
    pack: "data",
    category: Category::Ai,
    name: t("CLAUDE.md / AGENTS.md üretici", "CLAUDE.md / AGENTS.md generator"),
    summary: t(
        "package.json veya Cargo.toml'dan AI ajanına kısa bir proje rehberi yazar.",
        "Turn a package.json or Cargo.toml into a short project guide for AI agents.",
    ),
    keywords: "claude agents ai ajan prompt rules cursor kurallar rehber llm",
    input: Some(Input {
        label: t(
            "package.json, Cargo.toml ya da proje açıklaması",
            "package.json, Cargo.toml or a project description",
        ),
        example: t(
            r#"{
  "name": "kahve-dukkani",
  "description": "Kahve siparişi alan web uygulaması",
  "packageManager": "pnpm@10.0.0",
  "scripts": { "dev": "vite", "build": "vite build", "test": "vitest", "lint": "eslint ." },
  "dependencies": { "react": "^19.0.0", "zod": "^4.0.0" },
  "devDependencies": { "typescript": "^5.9.0", "vite": "^7.0.0", "vitest": "^3.0.0" }
}"#,
            r#"{
  "name": "coffee-shop",
  "description": "A web app for ordering coffee",
  "packageManager": "pnpm@10.0.0",
  "scripts": { "dev": "vite", "build": "vite build", "test": "vitest", "lint": "eslint ." },
  "dependencies": { "react": "^19.0.0", "zod": "^4.0.0" },
  "devDependencies": { "typescript": "^5.9.0", "vite": "^7.0.0", "vitest": "^3.0.0" }
}"#,
        ),
    }),
    params: &[
        Param::select(
            "language",
            t("Rehberin dili", "Guide language"),
            &[("en", same("English")), ("tr", same("Türkçe"))],
            "en",
        ),
        Param::long_text(
            "rules",
            t("Ajanın bilmesi gerekenler (her satır bir kural)", "Things the agent must know (one per line)"),
            "",
        ),
    ],
    run,
};

#[derive(Default)]
struct Project {
    name: String,
    about: String,
    stack: Vec<String>,
    commands: Vec<(String, String)>,
}

fn run(c: &Ctx) -> Res {
    let lang = if c.get("language") == "tr" { Lang::Tr } else { Lang::En };
    let src = c.input.trim();
    if src.is_empty() {
        return Err(c
            .t("Bir proje dosyası ya da açıklama yapıştır.", "Paste a project file or a description.")
            .into());
    }
    let p = if let Ok(Value::Object(o)) = serde_json::from_str(src) {
        npm(&Value::Object(o))
    } else if let Some(t) = toml::from_str::<toml::Table>(src)
        .ok()
        .filter(|t| t.contains_key("package") || t.contains_key("workspace"))
    {
        cargo(&t)
    } else {
        Project { about: src.into(), ..Default::default() }
    };

    let mut md = format!("# {}\n", if p.name.is_empty() { t("Proje", "Project").get(lang) } else { &p.name });
    if !p.about.is_empty() {
        md += &format!("\n{}\n", p.about);
    }
    if !p.stack.is_empty() {
        md += &format!("\n{}: {}\n", t("Teknolojiler", "Stack").get(lang), p.stack.join(", "));
    }
    if !p.commands.is_empty() {
        md += &format!("\n## {}\n\n```sh\n", t("Komutlar", "Commands").get(lang));
        let w = p.commands.iter().map(|(cmd, _)| cmd.chars().count()).max().unwrap_or(0);
        for (cmd, note) in &p.commands {
            let line = if note.is_empty() { cmd.clone() } else { format!("{cmd:w$}  # {note}") };
            md += &format!("{line}\n");
        }
        md += "```\n";
    }
    let rules: Vec<_> = c.get("rules").lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if !rules.is_empty() {
        md += &format!("\n## {}\n\n", t("Kurallar", "Rules").get(lang));
        for r in rules {
            md += &format!("- {}\n", r.trim_start_matches("- "));
        }
    }
    let mut out = Output::file(md, "md");
    if c.get("rules").trim().is_empty() {
        out = out.block(Block::Notes {
            title: c.t("Daha iyi olması için", "To make it better").into(),
            items: vec![Note {
                level: "info",
                line: None,
                text: c
                    .t(
                        "Koddan anlaşılmayanları kural olarak ekle: dokunulmaması gereken yerler, geçmişte tuzağa düşülen noktalar, işin ne zaman bitmiş sayıldığı.",
                        "Add rules for what the code cannot show: areas not to touch, past pitfalls, and when work counts as done.",
                    )
                    .into(),
            }],
        });
    }
    Ok(out)
}

fn npm(v: &Value) -> Project {
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let pm = s("packageManager");
    let pm = pm.split('@').next().filter(|p| !p.is_empty()).unwrap_or("npm");
    let run = if pm == "npm" { "npm run" } else { pm };
    let known = [
        "typescript",
        "react",
        "next",
        "vue",
        "nuxt",
        "svelte",
        "@sveltejs/kit",
        "astro",
        "solid-js",
        "@angular/core",
        "express",
        "fastify",
        "hono",
        "@nestjs/core",
        "electron",
        "react-native",
        "expo",
        "three",
        "tailwindcss",
        "prisma",
        "drizzle-orm",
        "zod",
        "vite",
        "vitest",
        "jest",
        "@playwright/test",
        "eslint",
        "@biomejs/biome",
        "prettier",
    ];
    let has = |k: &str| ["dependencies", "devDependencies"].iter().any(|d| v[*d].get(k).is_some());
    let mut commands = vec![(format!("{pm} install"), String::new())];
    if let Some(scripts) = v["scripts"].as_object() {
        commands.extend(
            scripts
                .iter()
                .filter(|(k, _)| !k.starts_with("pre") && !k.starts_with("post"))
                .map(|(k, cmd)| (format!("{run} {k}"), cmd.as_str().unwrap_or("").replace('\n', " "))),
        );
    }
    Project {
        name: s("name"),
        about: s("description"),
        stack: known.iter().filter(|k| has(k)).map(|k| k.to_string()).collect(),
        commands,
    }
}

fn cargo(t: &toml::Table) -> Project {
    let pkg =
        |k: &str| t.get("package").and_then(|p| p.get(k)).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let deps = t
        .get("dependencies")
        .or_else(|| t.get("workspace").and_then(|w| w.get("dependencies")))
        .and_then(|d| d.as_table());
    let mut stack = vec!["Rust".to_string()];
    stack.extend(deps.into_iter().flat_map(|d| d.keys().take(12).cloned()));
    let all = if t.contains_key("workspace") { " --workspace" } else { "" };
    Project {
        name: pkg("name"),
        about: pkg("description"),
        stack,
        commands: ["build", "test", "clippy"]
            .map(|c| {
                let tail = if c == "clippy" { " --all-targets -- -D warnings" } else { "" };
                (format!("cargo {c}{all}{tail}"), String::new())
            })
            .into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_project_files() {
        let go = |s: &str| TOOL.run(s, &Params::new(), &Env::default()).unwrap().text;
        let md = go(TOOL.input.unwrap().example.tr);
        assert!(md.contains("pnpm dev") && md.contains("react") && md.starts_with("# kahve"), "{md}");
        let md = go("[package]\nname = \"x\"\n[dependencies]\naxum = \"0.8\"");
        assert!(md.contains("cargo test") && md.contains("axum"), "{md}");
        assert!(go("Bir blog").contains("Bir blog"));
    }
}
