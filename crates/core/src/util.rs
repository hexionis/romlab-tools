//! Birden çok aracın kullandığı küçük yardımcılar.
#![allow(dead_code)] // Tek paketli WASM derlemelerinde bir kısmı kullanılmaz.

use base64::Engine;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};

/// Gün sayısını (1970-01-01 = 0) takvim tarihine çevirir.
pub fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

pub fn days(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = i64::from((m + 9) % 12);
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// 0 = pazar.
pub fn weekday(days: i64) -> u32 {
    (days + 4).rem_euclid(7) as u32
}

pub fn iso(secs: i64, offset_min: i64) -> String {
    let local = secs + offset_min * 60;
    let (y, m, d) = civil(local.div_euclid(86_400));
    let s = local.rem_euclid(86_400);
    let zone = if offset_min == 0 {
        "Z".to_string()
    } else {
        let sign = if offset_min < 0 { '-' } else { '+' };
        format!("{sign}{:02}:{:02}", offset_min.abs() / 60, offset_min.abs() % 60)
    };
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}{zone}", s / 3600, s / 60 % 60, s % 60)
}

/// "+03:00", "-5", "Z" → dakika.
pub fn offset(s: &str) -> Option<i64> {
    let s = s.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("z") || s.eq_ignore_ascii_case("utc") {
        return Some(0);
    }
    let (sign, rest) = match s.split_at_checked(1)? {
        ("-", r) => (-1, r),
        ("+", r) => (1, r),
        _ => (1, s),
    };
    if !rest.bytes().all(|b| b.is_ascii_digit() || b == b':') {
        return None;
    }
    let (h, m) = match rest.split_once(':') {
        Some((h, m)) => (h, m),
        None if rest.len() == 4 => rest.split_at(2),
        None => (rest, "0"),
    };
    let (h, m): (i64, i64) = (h.parse().ok()?, m.parse().ok()?);
    (h <= 14 && m < 60).then_some(sign * (h * 60 + m))
}

/// Boşlukları ve eksik dolguyu hoş gören, iki alfabeyi de tanıyan çözücü.
pub fn unbase64(s: &str) -> Option<Vec<u8>> {
    let cfg = GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent);
    let clean: String = s
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .map(|c| match c {
            '-' => '+',
            '_' => '/',
            c => c,
        })
        .collect();
    GeneralPurpose::new(&base64::alphabet::STANDARD, cfg).decode(clean).ok()
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn unhex(s: &str) -> Option<Vec<u8>> {
    let clean: Vec<u8> = s.bytes().filter(|b| !b.is_ascii_whitespace() && *b != b':').collect();
    if clean.is_empty() || !clean.len().is_multiple_of(2) {
        return None;
    }
    clean
        .chunks(2)
        .map(|c| Some(((c[0] as char).to_digit(16)? * 16 + (c[1] as char).to_digit(16)?) as u8))
        .collect()
}

/// "4k7", "4.7k", "10M", "20m", "330" → sayı.
pub fn si(s: &str) -> Option<f64> {
    let s = s.trim().trim_end_matches(['Ω', 'Ω', 'V', 'A', 'v']).trim().replace(',', ".");
    let scale = |c| {
        Some(match c {
            'n' => 1e-9,
            'u' | 'µ' => 1e-6,
            'm' => 1e-3,
            'r' | 'R' => 1.0,
            'k' | 'K' => 1e3,
            'M' => 1e6,
            'G' => 1e9,
            _ => return None,
        })
    };
    let v = if let Ok(v) = s.parse::<f64>() {
        v
    } else {
        let (i, c) = s.char_indices().find(|(_, c)| scale(*c).is_some())?;
        let (a, b) = (&s[..i], s[i + c.len_utf8()..].trim());
        let digits = |x: &str| x.bytes().all(|b| b.is_ascii_digit() || b == b'.');
        if a.trim().is_empty() || !digits(a.trim()) || !digits(b) {
            return None;
        }
        let n = if b.is_empty() { a.trim().to_string() } else { format!("{}.{b}", a.trim()) };
        n.parse::<f64>().ok()? * scale(c)?
    };
    v.is_finite().then_some(v)
}

/// 4700 → "4.7 k" (birim eklenmeye hazır).
pub fn eng(v: f64) -> String {
    let (div, unit) = match v.abs() {
        0.0 => (1.0, ""),
        a if a >= 1e9 => (1e9, "G"),
        a if a >= 1e6 => (1e6, "M"),
        a if a >= 1e3 => (1e3, "k"),
        a if a >= 1.0 => (1.0, ""),
        a if a >= 1e-3 => (1e-3, "m"),
        a if a >= 1e-6 => (1e-6, "µ"),
        _ => (1e-9, "n"),
    };
    format!("{} {unit}", trim(v / div, 3))
}

/// En çok `digits` ondalık; sondaki sıfırlar atılır.
pub fn trim(v: f64, digits: usize) -> String {
    let s = format!("{v:.digits$}");
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').into() } else { s }
}

const E24: [f64; 24] = [
    1.0, 1.1, 1.2, 1.3, 1.5, 1.6, 1.8, 2.0, 2.2, 2.4, 2.7, 3.0, 3.3, 3.6, 3.9, 4.3, 4.7, 5.1, 5.6, 6.2, 6.8,
    7.5, 8.2, 9.1,
];

/// 1 Ω – 9.1 MΩ arası satın alınabilir E24 değerleri.
pub fn e24() -> impl Iterator<Item = f64> {
    (0..7).flat_map(|e| E24.iter().map(move |b| (b * 10f64.powi(e) * 100.0).round() / 100.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_round_trips() {
        for d in (-800_000..800_000).step_by(97) {
            let (y, m, day) = civil(d);
            assert_eq!(days(y, m, day), d);
        }
        assert_eq!(iso(1_700_000_000, 180), "2023-11-15T01:13:20+03:00");
        assert_eq!(weekday(0), 4);
    }

    #[test]
    fn si_values() {
        assert_eq!(si("4k7"), Some(4700.0));
        assert_eq!(si("4,7 kΩ"), Some(4700.0));
        assert_eq!(si("20mA"), Some(0.02));
        assert_eq!(si("abc"), None);
        assert_eq!(si("inf"), None);
        assert_eq!(eng(4700.0), "4.7 k");
    }

    #[test]
    fn offsets() {
        assert_eq!(offset("+03:00"), Some(180));
        assert_eq!(offset("-0530"), Some(-330));
        assert_eq!(offset("+3"), Some(180));
        assert_eq!(offset("ü"), None);
    }
}
