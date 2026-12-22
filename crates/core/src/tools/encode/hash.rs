use crate::*;
use md5::Md5;
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha512};

pub const TOOL: Tool = Tool {
    id: "hash",
    pack: "encode",
    category: Category::Encode,
    name: t("Özet (hash) hesaplayıcı", "Hash calculator"),
    summary: t(
        "SHA-256, SHA-512, BLAKE3, SHA-1, MD5 ve CRC32 bir arada.",
        "SHA-256, SHA-512, BLAKE3, SHA-1, MD5 and CRC32 at once.",
    ),
    keywords: "sha256 sha512 sha1 md5 blake3 crc32 checksum özet karma digest",
    input: Some(Input { label: t("Metin", "Text"), example: same("romlab") }),
    params: &[Param::select(
        "algorithm",
        t("Zincire aktarılan özet", "Hash passed down the chain"),
        &[
            ("sha256", same("SHA-256")),
            ("sha512", same("SHA-512")),
            ("blake3", same("BLAKE3")),
            ("sha1", same("SHA-1")),
            ("md5", same("MD5")),
            ("crc32", same("CRC32")),
        ],
        "sha256",
    )],
    run,
};

fn run(c: &Ctx) -> Res {
    let b = c.input.as_bytes();
    let all = [
        ("sha256", "SHA-256", util::hex(&Sha256::digest(b))),
        ("sha512", "SHA-512", util::hex(&Sha512::digest(b))),
        ("blake3", "BLAKE3", util::hex(blake3::hash(b).as_bytes())),
        ("sha1", "SHA-1", util::hex(&Sha1::digest(b))),
        ("md5", "MD5", util::hex(&Md5::digest(b))),
        ("crc32", "CRC32", format!("{:08x}", crc32fast::hash(b))),
    ];
    let text = all.iter().find(|h| h.0 == c.get("algorithm")).map(|h| h.2.clone()).unwrap_or_default();
    Ok(Output::text(text).block(Block::Pairs {
        title: c.t("Bütün özetler", "Every hash").into(),
        rows: all.into_iter().map(|(_, n, v)| (n.into(), v)).collect(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_vectors() {
        let go = |a: &str| {
            TOOL.run("abc", &[("algorithm".into(), a.into())].into(), &Env::default()).unwrap().text
        };
        assert_eq!(go("sha256"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(go("md5"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(go("sha1"), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(go("crc32"), "352441c2");
        assert!(go("blake3").starts_with("6437b3ac38465133"));
    }
}
