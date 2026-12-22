# Plan

Sıralama ilkesi: önce her gün kullanılan ve sunucuya yük getirmeyenler, sonra durum tutanlar, en sonda ziyaretçi kodu çalıştıranlar. Her aşama tek başına yayınlanabilir.

## Aşama 1 — Temel ✅

- [x] Tek tanımdan web, API, CLI ve MCP
- [x] Akıllı kutu: yapıştırılanı tanır, sonucu hemen gösterir, arama da yapar
- [x] Araç zinciri ve paylaşılabilir bağlantı
- [x] Çevrimdışı mod
- [x] Türkçe ve İngilizce
- [x] Veri: biçim çevirici, JSON düzenleyici, JSON'dan tip üretici
- [x] Metin: görsel regex, fark bulucu, isim biçimleri
- [x] Kodlama: Base64/Hex/URL, özet, JWT, UUID, parola, Unix zamanı
- [x] Donanım: sayı ve bitler, register görselleştirici (C ve Rust), direnç renk kodu, gerilim bölücü, LED direnci
- [x] DevOps: Dockerfile doktoru, ağ hesaplayıcı, cron, chmod
- [x] AI: MCP sunucusu, CLAUDE.md/AGENTS.md üretici
- [x] Tasarım: renk, kontrast ve ton skalası

## Aşama 2 — Günlük kullanım genişliyor

Hepsi tarayıcıda çalışır, sunucu yükü yoktur.

- [ ] Compose üretici (`docker run` komutunu da çevirir)
- [ ] Sunucu boyutlandırıcı
- [ ] Token ve maliyet hesaplayıcı (fiyatlar tarihli bir veri dosyasından)
- [ ] Hata tercümanı: derleyici ve çalışma hatalarını sade dille açıklar (kural tabanlı)
- [ ] SVG/ikon/favicon fabrikası, ekran görüntüsü güzelleştirici, erişilebilirlik gözlüğü
- [ ] Tasarım sistemi üretici: tek renkten CSS değişkenleri, Tailwind, Figma çıktısı
- [ ] Lisans seçici, yaşayan cheatsheet'ler, dil karşılaştırıcı
- [ ] Biçim çeviriciye XML ve .env
- [ ] CLI için hazır indirmeler ve `romlab mcp` (internetsiz MCP)

## Aşama 3 — Donanım masası

- [ ] Tarayıcıdan seri port terminali (WebSerial), kayıt ve grafik
- [ ] I2C/SPI/UART çözücü (Saleae/sigrok CSV'si)
- [ ] İnteraktif pinout atlası: ESP32, RP2040/2350, STM32, Arduino; pin çakışma denetimi
- [ ] Register görselleştiriciye SVD dosyası desteği
- [ ] Devre hesaplayıcıları: RC/LC filtre, 555, regülatör, pil ömrü, yol genişliği, I2C pull-up

## Aşama 4 — Sunuculu araçlar

Buradan itibaren kısa süreli kayıt gerekir: SQLite, her kayda son kullanma tarihi, sıkı boyut sınırı.

- [ ] Webhook yakalayıcı (canlı akış)
- [ ] Anında sahte API
- [ ] Kendini silen paylaşım (şifre tarayıcıda çözülür, sunucu içeriği okuyamaz)
- [ ] Site röntgeni: DNS, SSL, başlıklar, hız (iç ağ adreslerine istek engellenir)
- [ ] Bilerek bozulan test sunucusu: gecikme, kopma, hatalı yanıt
- [ ] Kendi durumunu canlı gösteren sayfa, çalışma izleyici

## Aşama 5 — Birlikte

- [ ] Ortak oda: bir aracı ya da zinciri birlikte, canlı kullanma; ajan da odaya katılabilir
- [ ] Eklenti sistemi: başkasının yazdığı WASM araç, tarayıcıda yalıtılmış çalışır (aynı üç fonksiyonluk arayüz)
- [ ] Yeni araç üreten araç: tarif et, eklenti olarak denensin
- [ ] Repo röntgeni
- [ ] Açık kaynak alternatif kataloğu, günün bug'ı

## Aşama 6 — Atölyeler

Büyük, kendi arayüzü olan araçlar. Her biri ayrı yüklenir.

- [ ] SQL laboratuvarı (tarayıcıda SQLite)
- [ ] Typst / Markdown / Quarkdown editörü
- [ ] Shader atölyesi
- [ ] Regex için adım adım izleme ve ağaç görünümü

## Aşama 7 — Çılgın

- [ ] Hata müzesi
- [ ] Çökmüş sunucu oyunu
- [ ] 3D bilgisayar içi gezi
- [ ] 3D git zaman makinesi
- [ ] Site içinde işletim sistemi

## Aşama 8 — Yalıtılmış çalıştırma (en son)

Ziyaretçi kodu sunucuda çalışır. Ana siteden ayrı bir servis, tercihen ayrı makine; internetsiz, süre ve bellek sınırlı, her çalıştırmada sıfırdan (gVisor ya da microVM).

- [ ] Çok dilli çalıştırıcı
- [ ] Assembly görünümü
- [ ] Uzak donanım laboratuvarı (gerçek kartlar, kamera, sıra sistemi)
