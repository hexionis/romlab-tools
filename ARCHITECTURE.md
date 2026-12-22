# Mimari

## Ana fikir

Araç = saf bir fonksiyon + kendini anlatan bir tanım.

```
                     crates/core  (araçlar, akıllı kutu, zincir)
                          │
      ┌──────────────┬────┴─────────┬──────────────┐
  crates/wasm   crates/server   crates/server   crates/cli
   tarayıcı        /api/v1          /mcp          romlab
```

`Tool` tanımında ad, özet, girdi, ayarlar ve `run` fonksiyonu bulunur. Web formu, OpenAPI şeması, CLI yardımı ve MCP şeması bu tek tanımdan üretilir. Araca özel HTML veya JavaScript yoktur.

`run` bir `Output` döndürür:

- `text`: düz sonuç. Zincirde sonraki araca akan budur.
- `blocks`: aynı sonucun görsel anlatımı (tablo, bitler, fark, renkler, notlar…). Arayüz blok türlerini çizer.

Saat ve rastgelelik `Env` ile dışarıdan verilir. Bu sayede aynı kod dört yerde aynı sonucu verir ve test edilir.

## Tarayıcı: neden hafif kalıyor

- Sayfalar hazır HTML gelir. Tek CSS, tek JS dosyası vardır; çerçeve (React vb.) yoktur.
- Araçlar `data`, `text`, `regex`, `encode`, `hardware`, `ops`, `design` paketlerine bölünür. Her paket `crates/core`un bir özelliği (feature) ve ayrı bir `.wasm` dosyasıdır; ancak o paketten bir araç kullanılınca iner.
- Akıllı kutunun algılayıcısı ayrı ve küçük bir pakettir (`detect.wasm`); kutuya dokununca iner.
- WASM bir Web Worker içinde çalışır. 15 saniyeyi aşan iş durdurulur, sayfa donmaz.
- Köprü elle yazılmış üç fonksiyondur (`alloc`, `call`, `release`): JSON girer, JSON çıkar. Aynı arayüz ileride dış eklentilerin de sözleşmesi olacak.
- `sw.js` kullanılan dosyaları saklar; "İnternetsiz kullanıma indir" bütün siteyi kaydeder.

## Sunucu

- Bütün sayfalar açılışta bir kez üretilir, Brotli ile sıkıştırılır, bellekten verilir. Veritabanı yoktur; süreç durumsuzdur, istenildiği an yeniden başlatılabilir.
- Dosya adresleri içerik özetini taşır (`/a/<özet>/app.js`) ve kalıcı önbelleğe alınır. Değişmeyen paket yeni sürümde yeniden inmez.
- API ve MCP istekleri ayrı iş parçacıklarında çalışır. Sınırlar: 1 MB girdi, IP başına dakikada 120 istek, işlemci sayısı kadar eşzamanlı iş. Çöken bir araç yalnızca kendi isteğini etkiler.
- MCP, araçları tek tek listelemez; `find_tools`, `run_tool`, `run_chain`, `detect` sunar. Araç sayısı yüzlere çıkınca ajanın bağlamı dolmaz.

## Zincir yazımı

```
codec mode=decode | json indent=2 | types lang=rust name="Kullanıcı"
```

Bağlantılarda, API'de, CLI'da ve MCP'de aynıdır. Paylaşılan bağlantılarda girdi `#` işaretinden sonra durur; tarayıcılar bu kısmı sunucuya göndermez.

## Güvenlik

- Tarayıcıda çalışan araçlarda kullanıcı verisi cihazdan çıkmaz.
- Katı CSP: dışarıdan betik, stil veya bağlantı yok. Sonuçlar `textContent` ile yazılır.
- İmaj root olmayan kullanıcıyla çalışır, içinde kabuk yoktur.
- Ziyaretçi kodu bu süreçte asla çalışmaz (Aşama 8: ayrı servis, ayrı ağ).

## Yayın

Coolify, `Dockerfile`dan derler ve 8080 portuna bağlanır. TLS Cloudflare'dedir.

| Değişken | Varsayılan | Ne işe yarar |
| --- | --- | --- |
| `PORT` | `8080` | Dinlenen port |
| `PUBLIC_URL` | `https://tools.romlab.dev` | Örneklerdeki adres ve MCP'nin kabul ettiği alan adı |
| `DIST` | `dist` | Hazırlanmış web dosyaları |
