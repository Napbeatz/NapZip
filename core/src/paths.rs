//! Names of archives, their parts, and free names on disk.

use std::path::{Path, PathBuf};

/// A TAR inside another compressed file: shown and extracted in one step.
const TAR_EXTS: [&str; 13] =
    [".tar.gz", ".tgz", ".tar.bz2", ".tbz2", ".tbz", ".tar.xz", ".txz", ".tar.zst", ".tzst", ".tar.lzma", ".tlz", ".tar.z", ".taz"];

/// Everything NapZip opens when dropped or double-clicked.
const EXTS: [&str; 29] = [
    "zip", "7z", "rar", "tar", "gz", "tgz", "bz2", "tbz2", "tbz", "xz", "txz", "zst", "tzst", "lzma", "iso", "cab", "arj", "lzh", "lha", "wim", "z", "cpio", "rpm", "deb", "001", "zipx", "jar", "taz", "tlz",
];

fn lower_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default()
}

pub fn is_compressed_tar(p: &Path) -> bool {
    let n = lower_name(p);
    TAR_EXTS.iter().any(|e| n.ends_with(e) && n.len() > e.len())
}

pub fn is_archive_name(p: &Path) -> bool {
    p.extension().map(|e| EXTS.contains(&e.to_string_lossy().to_lowercase().as_str())).unwrap_or(false)
}

fn all_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// `x.part03.rar` → (`x`, 3)
fn rar_part(name: &str) -> Option<(&str, u32)> {
    let low = name.to_lowercase();
    let base = low.strip_suffix(".rar")?;
    let at = base.rfind(".part")?;
    let n = &base[at + 5..];
    if !all_digits(n) || !name.is_char_boundary(at) {
        return None;
    }
    Some((&name[..at], n.parse().ok()?))
}

/// Not the first part of a split archive: opening the first one covers it.
pub fn is_later_part(p: &Path) -> bool {
    let n = lower_name(p);
    if let Some((_, k)) = rar_part(&n) {
        return k > 1;
    }
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    (ext.len() == 3 && all_digits(&ext) && ext != "001" && p.with_extension("001").exists())
        || (ext.len() >= 3 && matches!(ext.as_bytes()[0], b'r' | b'z') && all_digits(&ext[1..]))
}

/// The archive's name without its extensions: `a.tar.gz` → `a`, `b.7z.001` → `b`.
pub fn stem(p: &Path) -> String {
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if let Some((b, _)) = rar_part(&name) {
        if !b.is_empty() {
            return b.to_string();
        }
    }
    let low = name.to_lowercase();
    // Lowercasing can change the byte length of a few letters; then use the plain way.
    if low.len() == name.len() {
        if let Some(e) = TAR_EXTS.iter().find(|e| low.ends_with(**e) && low.len() > e.len()) {
            return name[..name.len() - e.len()].to_string();
        }
    }
    let s = Path::new(&name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = Path::new(&name).extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
    if ext.len() == 3 && all_digits(&ext) {
        return stem(Path::new(&s));
    }
    let s = s.trim_end_matches(['.', ' ']).to_string();
    if s.is_empty() { name } else { s }
}

/// All files that make up one archive (itself, or every part of a split one).
pub fn all_parts(p: &Path) -> Vec<PathBuf> {
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let low = name.to_lowercase();
    let Some(dir) = p.parent() else { return vec![p.to_path_buf()] };
    let siblings = || -> Vec<String> { std::fs::read_dir(dir).map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default() };
    let mut out: Vec<PathBuf> = Vec::new();
    if let Some((base, _)) = rar_part(&low) {
        out = siblings().into_iter().filter(|s| rar_part(&s.to_lowercase()).is_some_and(|(b, _)| b == base)).map(|s| dir.join(s)).collect();
    } else if low.ends_with(".001") {
        let base = low[..low.len() - 3].to_string();
        out = siblings().into_iter().filter(|s| s.to_lowercase().strip_prefix(&base).is_some_and(|r| r.len() == 3 && all_digits(r))).map(|s| dir.join(s)).collect();
    } else if low.ends_with(".zip") || low.ends_with(".rar") {
        // old style: x.zip + x.z01…, x.rar + x.r00…
        let letter = if low.ends_with(".zip") { 'z' } else { 'r' };
        let base = low[..low.len() - 3].to_string();
        out = siblings()
            .into_iter()
            .filter(|s| {
                let l = s.to_lowercase();
                l == low || l.strip_prefix(&base).and_then(|r| r.strip_prefix(letter)).is_some_and(|d| d.len() >= 2 && all_digits(d))
            })
            .map(|s| dir.join(s))
            .collect();
    }
    if !out.iter().any(|x| x == p) {
        out.push(p.to_path_buf());
    }
    out.sort();
    out
}

/// `x`, or `x (2)`, `x (3)`… — the first that does not exist.
pub fn unique(p: &Path) -> PathBuf {
    if !exists(p) {
        return p.to_path_buf();
    }
    let dir = p.parent().unwrap_or(Path::new(""));
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let (base, ext) = if p.is_dir() { (name, String::new()) } else { split_ext(&name) };
    (2..).map(|n| dir.join(format!("{base} ({n}){ext}"))).find(|c| !exists(c)).unwrap()
}

/// A free archive name; split archives count as taken by their first part.
pub fn unique_archive(p: &Path) -> PathBuf {
    let taken = |c: &Path| exists(c) || exists(&with_suffix(c, ".001"));
    if !taken(p) {
        return p.to_path_buf();
    }
    let dir = p.parent().unwrap_or(Path::new(""));
    let (base, ext) = split_ext(&p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
    (2..).map(|n| dir.join(format!("{base} ({n}){ext}"))).find(|c| !taken(c)).unwrap()
}

pub fn with_suffix(p: &Path, s: &str) -> PathBuf {
    let mut o = p.as_os_str().to_owned();
    o.push(s);
    PathBuf::from(o)
}

/// Also true for a broken link, which `Path::exists` misses.
pub fn exists(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok()
}

fn split_ext(name: &str) -> (String, String) {
    if let Some(e) = TAR_EXTS.iter().find(|e| name.len() > e.len() && name.is_char_boundary(name.len() - e.len()) && name[name.len() - e.len()..].eq_ignore_ascii_case(e)) {
        let at = name.len() - e.len();
        return (name[..at].into(), name[at..].into());
    }
    match name.rfind('.') {
        Some(i) if i > 0 => (name[..i].into(), name[i..].into()),
        _ => (name.into(), String::new()),
    }
}

/// Removes characters Windows does not allow, and its reserved names.
pub fn safe_name(name: &str) -> String {
    let s: String = name.chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { '-' } else { c }).collect();
    let mut s = s.trim().trim_end_matches(['.', ' ']).chars().take(180).collect::<String>();
    let base = s.split('.').next().unwrap_or("").to_uppercase();
    let reserved = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (base.len() == 4 && (base.starts_with("COM") || base.starts_with("LPT")) && base.ends_with(|c: char| c.is_ascii_digit()));
    if reserved {
        s.insert(0, '_');
    }
    if s.is_empty() { "archive".into() } else { s }
}

/// A private work folder next to the result (same disk, so moving is instant).
/// It is deleted when this value goes away, whatever happened.
pub struct Stage(PathBuf);

impl Stage {
    pub fn new(parent: &Path) -> std::io::Result<Stage> {
        use std::sync::atomic::{AtomicU32, Ordering};
        static N: AtomicU32 = AtomicU32::new(0);
        std::fs::create_dir_all(parent)?;
        loop {
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
            let p = parent.join(format!(".napzip-{:x}-{:x}-{:x}", std::process::id(), N.fetch_add(1, Ordering::Relaxed), t));
            match std::fs::create_dir(&p) {
                Ok(()) => return Ok(Stage(p)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
    }
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        // The engine may still be letting go of a file right after a cancel.
        for _ in 0..20 {
            if std::fs::remove_dir_all(&self.0).is_ok() || !self.0.exists() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stems() {
        for (a, b) in [
            ("a.zip", "a"),
            ("تقرير 2026.tar.gz", "تقرير 2026"),
            ("b.7z.001", "b"),
            ("c.tar.gz.001", "c"),
            ("d.part01.rar", "d"),
            ("e.v1.2.zip", "e.v1.2"),
            ("f.TGZ", "f"),
            ("noext", "noext"),
            (".zip", ".zip"),
        ] {
            assert_eq!(stem(Path::new(a)), b, "{a}");
        }
    }

    #[test]
    fn parts() {
        let d = tempfile::tempdir().unwrap();
        for n in ["x.7z.001", "x.7z.002", "x.7z.003", "y.part1.rar", "y.part2.rar", "z.zip", "z.z01", "z.zipped", "other.7z.001"] {
            std::fs::write(d.path().join(n), b"").unwrap();
        }
        assert_eq!(all_parts(&d.path().join("x.7z.001")).len(), 3);
        assert_eq!(all_parts(&d.path().join("y.part1.rar")).len(), 2);
        assert_eq!(all_parts(&d.path().join("z.zip")).len(), 2);
        assert!(is_later_part(&d.path().join("x.7z.002")));
        assert!(!is_later_part(&d.path().join("x.7z.001")));
        assert!(is_later_part(&d.path().join("y.part2.rar")));
        assert!(!is_later_part(&d.path().join("y.part1.rar")));
    }

    #[test]
    fn free_names() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("a.tar.gz"), b"").unwrap();
        std::fs::write(d.path().join("b.zip.001"), b"").unwrap();
        assert_eq!(unique_archive(&d.path().join("a.tar.gz")).file_name().unwrap(), "a (2).tar.gz");
        assert_eq!(unique_archive(&d.path().join("b.zip")).file_name().unwrap(), "b (2).zip");
        assert_eq!(safe_name("a/b:c. "), "a-b-c");
        assert_eq!(safe_name("con.txt"), "_con.txt");
    }
}
