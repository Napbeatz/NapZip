//! Files opened from inside archives. They are extracted to a temporary folder,
//! and followed: a file changed there must never be thrown away silently, and
//! one from a protected archive must not stay behind.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone)]
struct Note {
    archive: PathBuf,
    item: String,
    file: PathBuf,
    size: u64,
    time: u64,
    /// It came out of a protected archive.
    secret: bool,
}

/// What the interface needs to ask about a changed file.
#[derive(Serialize, Clone, Debug)]
pub struct Changed {
    pub id: String,
    pub item: String,
    pub archive: PathBuf,
    /// When it was last saved.
    pub time: u64,
}

pub struct Held(PathBuf);

fn stamp(p: &Path) -> Option<(u64, u64)> {
    let m = std::fs::metadata(p).ok()?;
    let t = m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some((m.len(), t.as_millis() as u64))
}

impl Held {
    pub fn new(dir: PathBuf) -> Held {
        Held(dir)
    }

    /// Where the file with this id is extracted to.
    pub fn place(&self, id: &str) -> PathBuf {
        self.0.join(id)
    }

    fn note(&self, id: &str) -> PathBuf {
        self.0.join(format!("{id}.json"))
    }

    fn read(&self, id: &str) -> Option<Note> {
        if !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
            return None;
        }
        serde_json::from_slice(&std::fs::read(self.note(id)).ok()?).ok()
    }

    fn write(&self, id: &str, n: &Note) {
        let _ = std::fs::write(self.note(id), serde_json::to_vec(n).unwrap_or_default());
    }

    fn all(&self) -> Vec<(String, Note)> {
        let ids = std::fs::read_dir(&self.0).into_iter().flatten().flatten().filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".json").map(str::to_string));
        ids.filter_map(|id| self.read(&id).map(|n| (id, n))).collect()
    }

    /// Follow a file that was just extracted.
    pub fn add(&self, id: &str, archive: &Path, item: &str, file: &Path, secret: bool) {
        if let Some((size, time)) = stamp(file) {
            self.write(id, &Note { archive: archive.into(), item: item.into(), file: file.into(), size, time, secret });
        }
    }

    /// Changed since it was opened. A missing file is not a change.
    fn is_changed(n: &Note) -> bool {
        stamp(&n.file).is_some_and(|s| s != (n.size, n.time))
    }

    /// Files whose saving looks finished.
    pub fn changed(&self) -> Vec<Changed> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        let calm = |n: &Note| stamp(&n.file).is_some_and(|s| Duration::from_millis(s.1) + Duration::from_millis(1500) < now || Duration::from_millis(s.1) > now);
        self.all().into_iter().filter(|(_, n)| Self::is_changed(n) && calm(n)).map(|(id, n)| Changed { id, time: stamp(&n.file).map_or(0, |s| s.1), item: n.item, archive: n.archive }).collect()
    }

    /// A copy to work from, so saving again meanwhile is noticed as a new change.
    /// Returns the archive, the item and the copy.
    pub fn copy(&self, id: &str, to: &Path) -> std::io::Result<(PathBuf, String, PathBuf, (u64, u64))> {
        let n = self.read(id).ok_or(std::io::ErrorKind::NotFound)?;
        let s = stamp(&n.file).ok_or(std::io::ErrorKind::NotFound)?;
        std::fs::create_dir_all(to)?;
        let c = to.join(n.file.file_name().ok_or(std::io::ErrorKind::NotFound)?);
        std::fs::copy(&n.file, &c)?;
        Ok((n.archive, n.item, c, s))
    }

    /// The change was saved somewhere, or refused: only a later one is news.
    pub fn settle(&self, id: &str, at: Option<(u64, u64)>) {
        if let Some(mut n) = self.read(id) {
            if let Some((size, time)) = at.or_else(|| stamp(&n.file)) {
                (n.size, n.time) = (size, time);
                self.write(id, &n);
            }
        }
    }

    fn drop_one(&self, id: &str, n: &Note) {
        // Still open in its app: Windows refuses, and it is tried again next time.
        if std::fs::remove_file(&n.file).is_ok() || !n.file.exists() {
            let _ = std::fs::remove_dir_all(self.place(id));
            let _ = std::fs::remove_file(self.note(id));
        }
    }

    /// When the app closes: nothing from a protected archive stays in the open.
    pub fn close(&self) {
        for (id, n) in self.all() {
            if n.secret && !Self::is_changed(&n) {
                self.drop_one(&id, &n);
            }
        }
    }

    /// When the app starts: old files go. Changed ones stay, and are asked about.
    pub fn start(&self) {
        let notes = self.all();
        for (id, n) in &notes {
            let old = SystemTime::UNIX_EPOCH + Duration::from_millis(n.time) + Duration::from_secs(86400);
            let opened = std::fs::metadata(self.note(id)).and_then(|m| m.modified()).map(|t| t + Duration::from_secs(86400)).unwrap_or(old);
            if !Self::is_changed(n) && (n.secret || opened < SystemTime::now()) {
                self.drop_one(id, n);
            }
        }
        for e in std::fs::read_dir(&self.0).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !notes.iter().any(|(id, _)| name.strip_suffix(".json").unwrap_or(&name) == id) {
                let _ = if e.path().is_dir() { std::fs::remove_dir_all(e.path()) } else { std::fs::remove_file(e.path()) };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changed_files_are_kept_and_secret_ones_are_not() {
        let dir = std::env::temp_dir().join(format!("napzip-held-{}", std::process::id()));
        let h = Held::new(dir.clone());
        let put = |id: &str, secret: bool| {
            let f = h.place(id).join("تقرير.txt");
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(&f, "one").unwrap();
            h.add(id, Path::new("a.zip"), "مجلد/تقرير.txt", &f, secret);
            f
        };
        let edit = |f: &Path| {
            std::fs::write(f, "changed").unwrap();
            let t = SystemTime::now() - Duration::from_secs(60);
            std::fs::File::options().write(true).open(f).unwrap().set_modified(t).unwrap();
        };
        let (plain, secret, both) = (put("1-1", false), put("1-2", true), put("1-3", true));
        assert!(h.changed().is_empty());
        edit(&both);
        assert_eq!(h.changed().iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["1-3"]);
        h.close();
        assert!(plain.exists() && !secret.exists() && both.exists());
        std::fs::create_dir_all(dir.join("9-9")).unwrap();
        h.start();
        assert!(plain.exists() && both.exists() && !dir.join("9-9").exists());
        // Saved into the archive: no longer news, and gone at the next close.
        let (_, item, c, at) = h.copy("1-3", &dir.join("1-3-up")).unwrap();
        assert_eq!((item.as_str(), std::fs::read_to_string(c).unwrap().as_str()), ("مجلد/تقرير.txt", "changed"));
        h.settle("1-3", Some(at));
        assert!(h.changed().is_empty());
        h.close();
        assert!(!both.exists());
        assert!(h.copy("../x", &dir).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
