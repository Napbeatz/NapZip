//! Old ZIP files store Arabic names without saying in which encoding, so they
//! come out as gibberish. This looks at the raw name bytes and works out the
//! code page 7-Zip should use.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

pub const UTF8: u32 = 65001;
pub const ARABIC_WINDOWS: u32 = 1256;
pub const ARABIC_DOS: u32 = 720;

/// The code page to pass to 7-Zip, or `None` when the names are already fine.
pub fn detect(path: &Path) -> Option<u32> {
    guess(&raw_names(path)?)
}

/// Raw names that are neither plain ASCII nor marked as Unicode.
fn raw_names(path: &Path) -> Option<Vec<Vec<u8>>> {
    let mut f = File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let n = len.min(66_000);
    f.seek(SeekFrom::Start(len - n)).ok()?;
    let mut end = Vec::new();
    (&mut f).take(n).read_to_end(&mut end).ok()?;
    let at = end.windows(4).rposition(|w| w == b"PK\x05\x06")?;
    let e = end.get(at..at + 22)?;
    let size = u32::from_le_bytes(e[12..16].try_into().ok()?) as u64;
    let off = u32::from_le_bytes(e[16..20].try_into().ok()?) as u64;
    if size == u32::MAX as u64 || off == u32::MAX as u64 {
        return None; // ZIP64: written by modern tools, which mark Unicode names
    }
    // Self-extracting files have a program in front, which shifts every offset.
    let eocd = len - n + at as u64;
    let start = eocd.checked_sub(size)?;
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut dir = Vec::new();
    f.take(size.min(64 << 20)).read_to_end(&mut dir).ok()?;

    let mut names = Vec::new();
    let mut p = 0;
    while let Some(h) = dir.get(p..p + 46) {
        if &h[..4] != b"PK\x01\x02" {
            break;
        }
        let u16at = |i: usize| u16::from_le_bytes([h[i], h[i + 1]]) as usize;
        let (flags, nl, xl, cl) = (u16at(8), u16at(28), u16at(30), u16at(32));
        let name = dir.get(p + 46..p + 46 + nl)?;
        let extra = dir.get(p + 46 + nl..p + 46 + nl + xl)?;
        if flags & 0x800 == 0 && !name.is_ascii() && !has_unicode_extra(extra) {
            names.push(name.to_vec());
            if names.len() >= 2000 {
                break;
            }
        }
        p += 46 + nl + xl + cl;
    }
    Some(names)
}

/// Info-ZIP and WinRAR may store the Unicode name in extra field 0x7075.
fn has_unicode_extra(mut x: &[u8]) -> bool {
    while x.len() >= 4 {
        let id = u16::from_le_bytes([x[0], x[1]]);
        let n = u16::from_le_bytes([x[2], x[3]]) as usize;
        if id == 0x7075 {
            return true;
        }
        x = x.get(4 + n..).unwrap_or(&[]);
    }
    false
}

fn guess(names: &[Vec<u8>]) -> Option<u32> {
    if names.is_empty() {
        return None;
    }
    if names.iter().all(|n| std::str::from_utf8(n).is_ok()) {
        return Some(UTF8);
    }
    let score = |decode: &dyn Fn(u8) -> char| -> i64 {
        let mut s = 0i64;
        for n in names {
            let mut prev_arabic = false;
            for &b in n {
                if b < 0x80 {
                    prev_arabic = false;
                    continue;
                }
                let c = decode(b);
                let letter = matches!(c, '\u{0621}'..='\u{063A}' | '\u{0641}'..='\u{064A}');
                if letter {
                    // Common letters weigh more; runs of Arabic look like words.
                    s += if "اليمنورتبسدةعهفحقك".contains(c) { 3 } else { 1 };
                    if prev_arabic {
                        s += 1;
                    }
                } else if matches!(c, '\u{064B}'..='\u{0652}' | '\u{0640}' | '،' | '؛' | '؟' | '\u{00A0}') {
                    // marks, tatweel and punctuation: neutral
                } else {
                    s -= 4;
                }
                prev_arabic = letter;
            }
        }
        s
    };
    let win = score(&|b| {
        let one = [b];
        encoding_rs::WINDOWS_1256.decode_without_bom_handling(&one).0.chars().next().unwrap_or('\u{FFFD}')
    });
    let dos = score(&cp720);
    let best = win.max(dos);
    if best <= 0 {
        return None; // not Arabic: leave the choice to 7-Zip
    }
    Some(if win >= dos { ARABIC_WINDOWS } else { ARABIC_DOS })
}

/// Upper half of code page 720 (Arabic DOS); only letters matter here.
fn cp720(b: u8) -> char {
    match b {
        0x91 => '\u{0651}',
        0x92 => '\u{0652}',
        0x95 => '\u{0640}',
        0x98 => 'ء',
        0x99 => 'آ',
        0x9A => 'أ',
        0x9B => 'ؤ',
        0x9D => 'إ',
        0x9E => 'ئ',
        0x9F => 'ا',
        0xA0 => 'ب',
        0xA1 => 'ة',
        0xA2 => 'ت',
        0xA3 => 'ث',
        0xA4 => 'ج',
        0xA5 => 'ح',
        0xA6 => 'خ',
        0xA7 => 'د',
        0xA8 => 'ذ',
        0xA9 => 'ر',
        0xAA => 'ز',
        0xAB => 'س',
        0xAC => 'ش',
        0xAD => 'ص',
        0xE0 => 'ض',
        0xE1 => 'ط',
        0xE2 => 'ظ',
        0xE3 => 'ع',
        0xE4 => 'غ',
        0xE5 => 'ف',
        0xE7 => 'ق',
        0xE8 => 'ك',
        0xE9 => 'ل',
        0xEA => 'م',
        0xEB => 'ن',
        0xEC => 'ه',
        0xED => 'و',
        0xEE => 'ى',
        0xEF => 'ي',
        0xF1 => '\u{064B}',
        0xF2 => '\u{064C}',
        0xF3 => '\u{064D}',
        0xF4 => '\u{064E}',
        0xF5 => '\u{064F}',
        0xF6 => '\u{0650}',
        _ => '\u{FFFD}',
    }
}

/// Text files for preview: Unicode with or without a mark, or old Arabic.
pub fn decode_text(b: &[u8]) -> String {
    if let Some((enc, skip)) = encoding_rs::Encoding::for_bom(b) {
        return enc.decode_without_bom_handling(&b[skip..]).0.into_owned();
    }
    match std::str::from_utf8(b) {
        Ok(s) => s.to_string(),
        // Cut in the middle of a character at the preview limit: still UTF-8.
        Err(e) if e.error_len().is_none() && b.len() - e.valid_up_to() < 4 => String::from_utf8_lossy(&b[..e.valid_up_to()]).into_owned(),
        Err(_) => encoding_rs::WINDOWS_1256.decode_without_bom_handling(b).0.into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dos(s: &str) -> Vec<u8> {
        s.chars().map(|c| if c.is_ascii() { c as u8 } else { (0x80..=0xFF).find(|b| cp720(*b) == c).unwrap() }).collect()
    }
    fn win(s: &str) -> Vec<u8> {
        encoding_rs::WINDOWS_1256.encode(s).0.into_owned()
    }

    #[test]
    fn picks_the_right_code_page() {
        for name in ["تقرير الحضور.docx", "صورة.jpg", "مستندات/خطاب رسمي.pdf", "جدول الاختبارات النهائية.xlsx", "عقد.pdf"] {
            assert_eq!(guess(&[win(name)]), Some(ARABIC_WINDOWS), "1256: {name}");
            assert_eq!(guess(&[dos(name)]), Some(ARABIC_DOS), "720: {name}");
            assert_eq!(guess(&[name.as_bytes().to_vec()]), Some(UTF8), "utf-8: {name}");
        }
        assert_eq!(guess(&[]), None);
        // "café.txt" in code page 850 is not Arabic.
        assert_eq!(guess(&[vec![b'c', b'a', b'f', 0x82, b'.', b't']]), None);
    }

    #[test]
    fn text_preview() {
        assert_eq!(decode_text("مرحبا".as_bytes()), "مرحبا");
        assert_eq!(decode_text(&win("مرحبا")), "مرحبا");
        assert_eq!(decode_text(b"\xFF\xFEh\0i\0"), "hi");
        let cut = &"مرحبا".as_bytes()[..5];
        assert_eq!(decode_text(cut), "مر");
    }
}
