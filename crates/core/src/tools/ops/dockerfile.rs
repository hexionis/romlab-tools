use crate::*;

pub const TOOL: Tool = Tool {
    id: "dockerfile",
    pack: "ops",
    category: Category::Ops,
    name: t("Dockerfile doktoru", "Dockerfile doctor"),
    summary: t(
        "Dockerfile'ı güvenlik, boyut ve hız açısından muayene eder.",
        "Check a Dockerfile for security, size and speed problems.",
    ),
    keywords: "docker dockerfile lint hadolint container imaj image güvenlik optimize",
    input: Some(Input {
        label: same("Dockerfile"),
        example: same(
            "FROM node:latest\nWORKDIR app\nCOPY . .\nRUN npm install\nENV API_KEY=abc123\nRUN apt-get update\nRUN apt-get install curl\nCMD npm start\n",
        ),
    }),
    params: &[],
    run,
};

struct Inst {
    line: usize,
    cmd: String,
    args: String,
}

/// Devam satırlarını (`\`) birleştirir, yorumları ve heredoc gövdelerini atlar.
fn parse(src: &str) -> Vec<Inst> {
    let mut out: Vec<Inst> = vec![];
    let mut open: Option<Inst> = None;
    let mut heredoc: Option<String> = None;
    for (i, raw) in src.lines().enumerate() {
        let l = raw.trim();
        if let Some(end) = &heredoc {
            if l == end {
                heredoc = None;
            } else if let Some(last) = out.last_mut() {
                last.args += &format!(" ; {l}");
            }
            continue;
        }
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let more = l.ends_with('\\');
        let body = l.trim_end_matches('\\').trim();
        let mut inst = match open.take() {
            Some(mut o) => {
                o.args += &format!(" {body}");
                o
            }
            None => {
                let (cmd, args) = body.split_once(char::is_whitespace).unwrap_or((body, ""));
                Inst { line: i + 1, cmd: cmd.to_uppercase(), args: args.trim().into() }
            }
        };
        if more {
            open = Some(inst);
            continue;
        }
        if matches!(inst.cmd.as_str(), "RUN" | "COPY" | "ADD")
            && let Some((_, tail)) = inst.args.split_once("<<")
        {
            let word: String = tail
                .trim_start_matches('-')
                .trim_matches(['"', '\''])
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            if !word.is_empty() {
                heredoc = Some(word);
            }
        }
        inst.args = inst.args.trim().into();
        out.push(inst);
    }
    out.extend(open);
    out
}

fn run(c: &Ctx) -> Res {
    let all = parse(c.input);
    if !all.iter().any(|i| i.cmd == "FROM") {
        return Err(c
            .t(
                "FROM satırı yok; bu bir Dockerfile gibi görünmüyor.",
                "No FROM line; this does not look like a Dockerfile.",
            )
            .into());
    }
    let mut notes: Vec<Note> = vec![];
    let mut add = |level, line: usize, tr, en| {
        notes.push(Note { level, line: (line > 0).then_some(line), text: c.t(tr, en).into() })
    };
    let mut stages: Vec<String> = vec![];
    let mut copied_all = false;
    for i in &all {
        let a = i.args.as_str();
        let low = a.to_lowercase();
        match i.cmd.as_str() {
            "FROM" => {
                copied_all = false;
                let words: Vec<_> = a.split_whitespace().filter(|w| !w.starts_with("--")).collect();
                let image = words.first().copied().unwrap_or("");
                let tag = image.rsplit('/').next().unwrap_or("").split_once(':').map(|t| t.1);
                let own = image == "scratch"
                    || image.contains('$')
                    || image.contains('@')
                    || stages.contains(&image.to_lowercase());
                if !own && matches!(tag, None | Some("latest")) {
                    add(
                        "warn",
                        i.line,
                        "Sürüm sabitlenmemiş (latest). Bir gün kendiliğinden bozulabilir; node:24-slim gibi yaz.",
                        "Unpinned version (latest) can break without warning; pin it, e.g. node:24-slim.",
                    );
                }
                if let [.., as_, name] = words[..]
                    && as_.eq_ignore_ascii_case("as")
                {
                    stages.push(name.to_lowercase());
                }
            }
            "RUN" => {
                if low.contains("apt-get install") || low.contains("apt install") {
                    if !low.contains("-y") && !low.contains("--yes") && !low.contains("-qq") {
                        add(
                            "error",
                            i.line,
                            "apt-get install onay bekler ve derleme durur; -y ekle.",
                            "apt-get install waits for confirmation and fails the build; add -y.",
                        );
                    }
                    if !low.contains("apt-get update") && !low.contains("apt update") {
                        add(
                            "warn",
                            i.line,
                            "update ayrı satırda: önbellekteki eski listeyi kullanabilir. Aynı RUN içinde `apt-get update && apt-get install` yaz.",
                            "update is in another layer and may be stale; use `apt-get update && apt-get install` in one RUN.",
                        );
                    }
                    if !low.contains("/var/lib/apt/lists") && !low.contains("type=cache") {
                        add(
                            "info",
                            i.line,
                            "Paket listeleri imajda kalıyor; sonuna `&& rm -rf /var/lib/apt/lists/*` ekle.",
                            "Package lists stay in the image; append `&& rm -rf /var/lib/apt/lists/*`.",
                        );
                    }
                    if !low.contains("--no-install-recommends") {
                        add(
                            "info",
                            i.line,
                            "--no-install-recommends gereksiz paketleri engeller.",
                            "--no-install-recommends avoids unneeded packages.",
                        );
                    }
                }
                if low.contains("apk add") && !low.contains("--no-cache") && !low.contains("type=cache") {
                    add(
                        "info",
                        i.line,
                        "apk add --no-cache imajı küçültür.",
                        "apk add --no-cache keeps the image smaller.",
                    );
                }
                if low.contains("pip install")
                    && !low.contains("--no-cache-dir")
                    && !low.contains("type=cache")
                {
                    add(
                        "info",
                        i.line,
                        "pip install --no-cache-dir imajı küçültür.",
                        "pip install --no-cache-dir keeps the image smaller.",
                    );
                }
                if copied_all
                    && [
                        "npm install",
                        "npm ci",
                        "npm i ",
                        "pnpm install",
                        "pnpm i ",
                        "yarn install",
                        "pip install -r",
                        "bundle install",
                        "composer install",
                        "go mod download",
                    ]
                    .iter()
                    .any(|k| low.contains(k))
                {
                    add(
                        "warn",
                        i.line,
                        "Kod, bağımlılıklardan önce kopyalanmış: her kod değişikliğinde hepsi yeniden iner. Önce yalnızca paket dosyalarını kopyala.",
                        "Source is copied before dependencies, so every change reinstalls them. Copy only the manifest files first.",
                    );
                }
                if low.split(['&', ';', '|']).any(|p| p.trim() == "npm install") {
                    add(
                        "info",
                        i.line,
                        "npm ci, kilit dosyasındaki sürümleri birebir kurar; npm install yerine onu kullan.",
                        "npm ci installs exactly what the lockfile says; prefer it over npm install.",
                    );
                }
                if (low.contains("curl") || low.contains("wget"))
                    && ["| sh", "| bash", "|sh", "|bash"].iter().any(|k| low.contains(k))
                {
                    add(
                        "warn",
                        i.line,
                        "İnternetten inen betik doğrulanmadan çalıştırılıyor.",
                        "A downloaded script runs without verification.",
                    );
                }
                if low.starts_with("sudo ") || low.contains(" sudo ") {
                    add(
                        "info",
                        i.line,
                        "sudo gereksiz; derlemede zaten root'sun.",
                        "sudo is unnecessary; builds already run as root.",
                    );
                }
                if low.contains("chmod 777") || low.contains("chmod -r 777") {
                    add(
                        "warn",
                        i.line,
                        "chmod 777 herkese yazma izni verir.",
                        "chmod 777 makes files world-writable.",
                    );
                }
                if low.starts_with("cd ") && !low.contains("&&") && !low.contains(';') {
                    add(
                        "warn",
                        i.line,
                        "cd bir sonraki satıra etki etmez; WORKDIR kullan.",
                        "cd does not carry over to the next line; use WORKDIR.",
                    );
                }
            }
            "COPY" | "ADD" => {
                let words: Vec<_> = a.split_whitespace().filter(|w| !w.starts_with("--")).collect();
                if !a.contains("--from") && matches!(words.first(), Some(&"." | &"./" | &"*")) {
                    copied_all = true;
                }
                if i.cmd == "ADD"
                    && !words
                        .first()
                        .is_some_and(|w| w.contains("://") || w.contains(".tar") || w.ends_with(".tgz"))
                {
                    add(
                        "info",
                        i.line,
                        "Düz kopyalama için COPY yeterli; ADD arşiv açıp internetten indirebilir.",
                        "Use COPY for plain files; ADD can also unpack archives and fetch URLs.",
                    );
                }
                if words.iter().any(|w| w.ends_with(".env") || w.contains("id_rsa") || w.ends_with(".pem")) {
                    add(
                        "error",
                        i.line,
                        "Gizli dosya imaja giriyor; imajı alan herkes okuyabilir.",
                        "A secret file ends up in the image, readable by anyone who pulls it.",
                    );
                }
            }
            "ENV" | "ARG" => {
                let secret = |k: &str| {
                    ["PASSWORD", "SECRET", "TOKEN", "API_KEY", "APIKEY", "PRIVATE_KEY"]
                        .iter()
                        .any(|s| k.to_uppercase().contains(s))
                };
                let set = match a.split_once(char::is_whitespace) {
                    Some((k, v)) if !k.contains('=') => secret(k) && !v.contains('$'),
                    _ => a.split_whitespace().filter_map(|p| p.split_once('=')).any(|(k, v)| {
                        secret(k) && !v.trim_matches(['"', '\'']).is_empty() && !v.contains('$')
                    }),
                };
                if set {
                    add(
                        "error",
                        i.line,
                        "Gizli değer imaja yazılmış; `docker history` ile okunur. Çalışma anında ortam değişkeni olarak ver.",
                        "A secret is baked into the image and visible via `docker history`. Pass it at runtime.",
                    );
                }
            }
            "WORKDIR" if !a.trim_matches('"').starts_with(['/', '$']) && !a.contains(':') => add(
                "warn",
                i.line,
                "WORKDIR göreli; /app gibi tam yol yaz.",
                "Relative WORKDIR; use an absolute path such as /app.",
            ),
            "CMD" | "ENTRYPOINT" if !a.starts_with('[') => add(
                "warn",
                i.line,
                "Kabuk biçimi: durdurma sinyali uygulamaya ulaşmaz, kapanış yavaşlar. [\"komut\", \"argüman\"] biçimini kullan.",
                "Shell form swallows stop signals and slows shutdown. Use the [\"cmd\", \"arg\"] form.",
            ),
            "MAINTAINER" => add(
                "info",
                i.line,
                "MAINTAINER kaldırıldı; LABEL kullan.",
                "MAINTAINER is deprecated; use LABEL.",
            ),
            "EXPOSE" | "LABEL" | "USER" | "VOLUME" | "HEALTHCHECK" | "SHELL" | "STOPSIGNAL" | "ONBUILD"
            | "WORKDIR" | "CMD" | "ENTRYPOINT" => {}
            _ => add("error", i.line, "Bilinmeyen komut.", "Unknown instruction."),
        }
    }
    let last = all.iter().rposition(|i| i.cmd == "FROM").unwrap_or(0);
    let tail = &all[last..];
    let base = tail[0].args.to_lowercase();
    match tail.iter().rfind(|i| i.cmd == "USER") {
        Some(u) if matches!(u.args.as_str(), "root" | "0" | "0:0") => {
            add("warn", u.line, "Uygulama root olarak çalışıyor.", "The app runs as root.")
        }
        None if !base.contains("nonroot") && !base.contains("rootless") && !base.contains("unprivileged") => {
            add(
                "warn",
                0,
                "USER yok: uygulama root olarak çalışır. Yetkisiz bir kullanıcı tanımla.",
                "No USER: the app runs as root. Switch to an unprivileged user.",
            )
        }
        _ => {}
    }
    if !tail.iter().any(|i| i.cmd == "HEALTHCHECK") {
        add(
            "info",
            0,
            "HEALTHCHECK yok; uygulama donarsa Docker bunu fark etmez.",
            "No HEALTHCHECK; Docker will not notice if the app hangs.",
        );
    }

    let rank = |l: &str| ["error", "warn", "info", "ok"].iter().position(|x| *x == l);
    notes.sort_by_key(|n| (rank(n.level), n.line.unwrap_or(usize::MAX)));
    let count = |l: &str| notes.iter().filter(|n| n.level == l).count();
    let score = 100usize.saturating_sub(count("error") * 20 + count("warn") * 8 + count("info") * 3);
    let text = notes
        .iter()
        .map(|n| {
            format!(
                "[{}] {}{}",
                n.level,
                n.line.map_or(String::new(), |l| format!("{} {l}: ", c.t("satır", "line"))),
                n.text
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    if notes.is_empty() {
        notes.push(Note {
            level: "ok",
            line: None,
            text: c.t("Sorun bulunmadı.", "No problems found.").into(),
        });
    }
    Ok(Output {
        text: format!("{}: {score}/100\n{text}", c.t("Sağlık puanı", "Health score")),
        text_hidden: true,
        ext: None,
        blocks: vec![Block::Notes {
            title: format!("{}: {score}/100", c.t("Sağlık puanı", "Health score")),
            items: notes,
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn go(s: &str) -> String {
        TOOL.run(s, &Params::new(), &Env::default()).unwrap().text
    }

    #[test]
    fn finds_problems() {
        let o = go(TOOL.input.unwrap().example.tr);
        for want in [
            "Unpinned",
            "Relative WORKDIR",
            "before dependencies",
            "docker history",
            "add -y",
            "Shell form",
            "No USER",
        ] {
            assert!(o.contains(want), "{want}\n{o}");
        }
    }

    #[test]
    fn clean_file_is_clean() {
        let o = go(
            "FROM rust:1.99-slim AS build\nWORKDIR /src\nCOPY . .\nRUN cargo build \\\n  --release\nFROM build AS x\nFROM debian:13-slim\nCOPY --from=build /src/a /a\nRUN <<EOF\necho hi\nEOF\nUSER app\nHEALTHCHECK CMD [\"/a\"]\nCMD [\"/a\"]\n",
        );
        assert_eq!(o, "Health score: 100/100\n");
        assert!(TOOL.run("merhaba", &Params::new(), &Env::default()).is_err());
    }
}
