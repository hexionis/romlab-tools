//! `cargo web` — tarayıcıya gidecek her şeyi `dist/` altına hazırlar.

use std::path::Path;
use std::process::Command;
use std::{env, fs, io::Write, time::Instant};

/// WASM paketleri. "detect": özelliksiz derleme, yalnızca akıllı kutu.
const PACKS: &[&str] = &["detect", "data", "text", "regex", "encode", "hardware", "ops", "design"];

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).expect("depo kökü");
    env::set_current_dir(root).expect("depo köküne geçiş");
    let dist = Path::new("dist");
    if dist.exists() {
        fs::remove_dir_all(dist).expect("eski dist silinemedi");
    }
    copy(Path::new("web"), dist);

    let wasm = "target/wasm32-unknown-unknown/wasm/romlab_wasm.wasm";
    for pack in PACKS {
        let start = Instant::now();
        let mut cmd = Command::new(env::var("CARGO").unwrap_or("cargo".into()));
        cmd.args(["build", "--quiet", "--locked", "-p", "romlab-wasm", "--profile", "wasm"]);
        cmd.args(["--target", "wasm32-unknown-unknown"]);
        if *pack != "detect" {
            cmd.args(["--features", pack]);
        }
        assert!(cmd.status().expect("cargo çalışmadı").success(), "{pack} derlenemedi");
        let bytes = fs::read(wasm).expect("wasm çıktısı");
        let small = compress(&bytes);
        println!(
            "{pack:9} {:4} KB → {:3} KB  ({:.1} sn)",
            bytes.len() / 1024,
            small.len() / 1024,
            start.elapsed().as_secs_f32()
        );
        fs::write(dist.join(format!("{pack}.wasm")), bytes).expect("yazım");
        fs::write(dist.join(format!("{pack}.wasm.br")), small).expect("yazım");
    }
}

fn compress(bytes: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    let mut w = brotli::CompressorWriter::new(&mut out, 1 << 16, 11, 22);
    w.write_all(bytes).expect("bellek içi yazım");
    drop(w);
    out
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("klasör");
    for e in fs::read_dir(from).expect("web/ klasörü") {
        let e = e.expect("dosya");
        let target = to.join(e.file_name());
        if e.path().is_dir() {
            copy(&e.path(), &target);
        } else {
            fs::copy(e.path(), target).expect("kopyalama");
        }
    }
}
