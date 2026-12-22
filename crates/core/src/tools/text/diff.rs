use crate::*;
use similar::{ChangeTag, TextDiff};

pub const TOOL: Tool = Tool {
    id: "diff",
    pack: "text",
    category: Category::Text,
    name: t("Fark bulucu", "Diff"),
    summary: t(
        "İki metni karşılaştırır, satır içindeki farkı da gösterir.",
        "Compare two texts, down to the changed words.",
    ),
    keywords: "diff compare karşılaştır fark patch unified değişiklik",
    input: Some(Input {
        label: t("Eski", "Old"),
        example: same("port = 3000\nhost = \"localhost\"\nlog = \"info\"\n"),
    }),
    params: &[
        Param::long_text(
            "new",
            t("Yeni", "New"),
            "port = 8080\nhost = \"localhost\"\nlog = \"info\"\ncache = true\n",
        ),
        Param::flag(
            "trim",
            t("Satır başı/sonu boşluklarını yok say", "Ignore leading/trailing spaces"),
            "false",
        ),
    ],
    run,
};

fn run(c: &Ctx) -> Res {
    let clean = |s: &str| {
        if c.flag("trim") {
            s.lines().map(|l| format!("{}\n", l.trim())).collect()
        } else {
            s.replace("\r\n", "\n")
        }
    };
    let (old, new) = (clean(c.input), clean(c.get("new")));
    if new.len() > MAX_INPUT {
        return Err(c.t("Girdi 1 MB sınırını aşıyor.", "Input exceeds the 1 MB limit.").into());
    }
    // Birbirine hiç benzemeyen büyük metinlerde sunucuyu kilitlemesin.
    // Tarayıcıda saat yoktur; orada bu işi işçiyi durduran zaman aşımı yapar.
    let deadline = (!cfg!(target_arch = "wasm32"))
        .then(|| std::time::Instant::now() + std::time::Duration::from_secs(1));
    let mut config = TextDiff::configure();
    if let Some(d) = deadline {
        config.deadline(d);
    }
    let diff = config.diff_lines(old.as_str(), new.as_str());

    let (mut added, mut removed) = (0, 0);
    let mut lines = vec![];
    for (i, group) in diff.grouped_ops(3).iter().enumerate() {
        if i > 0 {
            lines.push(DiffLine { op: "…", old: None, new: None, parts: vec![] });
        }
        for op in group {
            for ch in diff.iter_inline_changes_deadline(op, deadline) {
                let op = match ch.tag() {
                    ChangeTag::Equal => " ",
                    ChangeTag::Delete => {
                        removed += 1;
                        "-"
                    }
                    ChangeTag::Insert => {
                        added += 1;
                        "+"
                    }
                };
                lines.push(DiffLine {
                    op,
                    old: ch.old_index().map(|i| i + 1),
                    new: ch.new_index().map(|i| i + 1),
                    parts: ch
                        .iter_strings_lossy()
                        .map(|(hl, s)| (s.trim_end_matches('\n').to_string(), hl))
                        .collect(),
                });
            }
        }
    }
    let text = diff.unified_diff().header("old", "new").to_string();
    if added + removed == 0 {
        return Ok(Output { text_hidden: true, ..Output::text("") }.block(Block::Notes {
            title: String::new(),
            items: vec![Note {
                level: "ok",
                line: None,
                text: c.t("İki metin aynı.", "Both texts are identical.").into(),
            }],
        }));
    }
    Ok(Output { text, ext: Some("diff"), text_hidden: true, blocks: vec![Block::Diff { lines }] })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diffs() {
        let go = |a: &str, b: &str| TOOL.run(a, &[("new".into(), b.into())].into(), &Env::default()).unwrap();
        let out = go("a\nb\n", "a\nc\n");
        assert!(out.text.contains("-b\n+c"), "{}", out.text);
        assert_eq!(go("a\r\n", "a\n").text, "");
    }

    #[test]
    fn huge_unrelated_inputs_finish() {
        let a: String = (0..60_000u64).map(|i| format!("{}\n", i * 7919 % 100_003)).collect();
        let b: String = (0..60_000u64).map(|i| format!("{}\n", i * 104_729 % 99_991)).collect();
        let start = std::time::Instant::now();
        TOOL.run(&a, &[("new".into(), b)].into(), &Env::default()).unwrap();
        assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
    }
}
