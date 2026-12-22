# Romlab Tools

tools.romlab.dev — her geliştiricinin ihtiyacı olan araçlar tek yerde. Bir araç bir kez Rust'ta yazılır; web, API, CLI ve MCP'de çalışır. Sahibi kod bilmez: onunla Türkçe ve sade konuş, yapması gerekeni adım adım anlat.

## Komutlar

```sh
cargo test                # çekirdek ve sunucu testleri
cargo lint                # clippy, uyarılar hata sayılır
cargo web                 # web/ + WASM paketleri → dist/
cargo dev                 # http://localhost:8080 (önce cargo web)
cargo romlab list         # komut satırı aracı
```

`web/` altındaki bir dosyayı değiştirince `cp web/*.* dist/` ve sunucuyu yeniden başlatmak yeter; `cargo web` yalnızca Rust araçları değişince gerekir.

## Bilmen gerekenler

- Yeni araç: `crates/core/src/tools/<paket>/` altına bir dosya, `tools/mod.rs` listesine bir satır. Form, API, CLI ve MCP kendiliğinden gelir. Tarayıcı kodu araçları tanımaz; yeni bir görünüm gerekiyorsa `Block`a tür ekle.
- Araçlar saate, rastgeleliğe, ağa ve diske dokunmaz; hepsi `Env`den gelir. WASM'de `Instant::now()` çöker.
- Bütün metinler iki dilli: `t("Türkçe", "English")`.
- İlk açılışta WASM inmez. Bunu bozma; ağır bağımlılık yeni bir paket demektir.
- Ziyaretçinin kodunu bu süreçte çalıştırma. O iş ayrı, izole bir ortamındır (PLAN.md, Aşama 8).
- Kullanıcıya görünen değişiklik CHANGELOG.md'ye yazılır.

Mimari: [ARCHITECTURE.md](ARCHITECTURE.md) · Sıradaki işler: [PLAN.md](PLAN.md)
