//! Warnings about files worth a second look before running them.
//! This is not an antivirus: it only looks at names.

use serde::Serialize;

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub enum Risk {
    /// `invoice.pdf.exe`: a program dressed up as a document.
    Disguised,
    /// Scripts and shortcuts: rarely expected, and they can run anything.
    Script,
    /// A normal program or installer.
    Program,
}

const PROGRAMS: [&str; 8] = ["exe", "msi", "msix", "appx", "com", "scr", "pif", "cpl"];
const SCRIPTS: [&str; 16] = ["bat", "cmd", "ps1", "vbs", "vbe", "js", "jse", "wsf", "wsh", "hta", "lnk", "url", "reg", "scf", "msc", "chm"];
const DOCS: [&str; 22] = ["pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "jpg", "jpeg", "png", "gif", "mp3", "mp4", "zip", "rar", "csv", "rtf", "webp", "mov", "heic", "html"];

pub fn check(path: &str) -> Option<Risk> {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    // Hidden direction marks can make "gpj.exe" read as "exe.jpg".
    let hidden = name.chars().any(|c| matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'));
    let low = name.trim_end_matches(['.', ' ']).to_lowercase();
    let mut it = low.rsplit('.');
    let ext = it.next()?;
    let prev = it.next().map(str::trim)?;
    let runs = PROGRAMS.contains(&ext) || SCRIPTS.contains(&ext);
    if !runs {
        return None;
    }
    // A long run of spaces pushes the real ending out of sight.
    if hidden || name.contains("     ") || (DOCS.contains(&prev) && low.matches('.').count() >= 2) {
        return Some(Risk::Disguised);
    }
    // Scripts inside source code are normal, but .js in a web project is not a threat signal.
    if ext == "js" && path.contains(['/', '\\']) {
        return None;
    }
    Some(if SCRIPTS.contains(&ext) { Risk::Script } else { Risk::Program })
}

/// Opening this file runs something.
pub fn runs(path: &str) -> bool {
    let ext = path.trim_end_matches(['.', ' ']).rsplit('.').next().unwrap_or("").to_lowercase();
    PROGRAMS.contains(&ext.as_str()) || SCRIPTS.contains(&ext.as_str()) || ext == "jar"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(check("a/فاتورة.pdf.exe"), Some(Risk::Disguised));
        assert_eq!(check("photo\u{202E}gpj.exe"), Some(Risk::Disguised));
        assert_eq!(check("doc.txt            .scr"), Some(Risk::Disguised));
        assert_eq!(check("setup.exe"), Some(Risk::Program));
        assert_eq!(check("Setup.v1.2.exe"), Some(Risk::Program));
        assert_eq!(check("run.BAT"), Some(Risk::Script));
        assert_eq!(check("site/app.js"), None);
        assert_eq!(check("تقرير.docx"), None);
        assert_eq!(check("exe"), None);
        assert!(runs("a/b.LNK") && !runs("a/b.png"));
    }
}
