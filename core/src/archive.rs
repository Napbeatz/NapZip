//! Reading, testing, extracting and editing archives.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::args;
use crate::engine::{Cancel, Engine, Error, Progress, Result, quiet};
use crate::paths::{self, Stage};
use crate::risk::{self, Risk};

/// One file or folder inside an archive. Short names: lists can be very long.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Entry {
    /// Path with `/` between folders.
    pub p: String,
    /// Is a folder.
    pub d: bool,
    /// Size, and size inside the archive.
    pub s: u64,
    pub k: u64,
    /// Modified, `2026-12-23 08:15`.
    pub m: String,
    /// Encrypted.
    pub e: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r: Option<Risk>,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    /// `zip`, `7z`, `Rar5`, `tar.gzip`…
    pub kind: String,
    pub entries: Vec<Entry>,
    pub encrypted: bool,
    pub names_encrypted: bool,
    pub volumes: u32,
    pub comment: String,
    pub method: String,
    /// Bytes on disk, and bytes once extracted.
    pub packed: u64,
    pub total: u64,
    /// Files can be added, removed and renamed.
    pub editable: bool,
    /// Names were stored without an encoding, and this one was chosen.
    pub codepage: Option<u32>,
    /// Expands to far more than it should: possibly made to fill the disk.
    pub bomb: bool,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum Conflict {
    #[default]
    Rename,
    Overwrite,
    Skip,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    /// A folder is made only when the archive would scatter files around.
    #[default]
    Smart,
    /// Always a folder named after the archive.
    Folder,
    /// Straight into the destination.
    Here,
}

#[derive(Clone, Debug, Default)]
pub struct ExtractOpts {
    pub archive: PathBuf,
    pub dest: PathBuf,
    pub mode: Mode,
    pub conflict: Conflict,
    pub password: Option<String>,
    /// Only these entries; empty means everything.
    pub items: Vec<String>,
    /// The folder being viewed: chosen items land in `dest` without it.
    pub base: String,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Extracted {
    /// What to show in Explorer afterwards.
    pub folder: PathBuf,
    pub select: Option<PathBuf>,
    pub files: usize,
    pub warnings: Vec<String>,
}

fn native(p: &str) -> String {
    if cfg!(windows) { p.replace('/', "\\") } else { p.to_string() }
}

fn long(flag: &str, p: &Path) -> OsString {
    let mut o = OsString::from(flag);
    o.push(p);
    o
}

/// A list file: names go through it, so thousands of them fit, and names that
/// start with `-` or `@` are not taken for options.
pub(crate) fn list_file(dir: &Path, name: &str, items: impl IntoIterator<Item = String>) -> Result<OsString> {
    let p = dir.join(name);
    let mut text = String::new();
    for i in items {
        if i.contains(['\n', '\r']) {
            return Err(Error::Unsupported);
        }
        // Quotes keep spaces at either end; a name cannot contain one on Windows.
        if i.contains('"') { text.push_str(&i) } else { text.push_str(&format!("\"{i}\"")) }
        text.push('\n');
    }
    std::fs::write(&p, text)?;
    Ok(long("@", &p))
}

/// Work folder for list files, outside the user's folders.
pub(crate) fn temp_stage() -> Result<Stage> {
    Ok(Stage::new(&std::env::temp_dir())?)
}

pub(crate) fn is_zip(p: &Path) -> bool {
    use std::io::Read;
    let mut b = [0u8; 2];
    std::fs::File::open(p).and_then(|mut f| f.read_exact(&mut b)).is_ok() && &b == b"PK"
}

fn cp_args(archive: &Path) -> (Option<u32>, Vec<OsString>) {
    let cp = if is_zip(archive) { crate::names::detect(archive) } else { None };
    (cp, cp.map(|c| args![format!("-mcp={c}")]).unwrap_or_default())
}

const TAR_OUT: [&str; 5] = ["x", "-so", "-bso0", "-bse2", "-sccUTF-8"];

fn tar_out(archive: &Path) -> Vec<OsString> {
    let mut a: Vec<OsString> = TAR_OUT.iter().map(OsString::from).collect();
    a.push("--".into());
    a.push(archive.into());
    a
}

fn str_opt(s: &Option<String>) -> Option<&str> {
    s.as_deref().filter(|s| !s.is_empty())
}

pub fn list(eng: &Engine, archive: &Path, pw: Option<&str>, cancel: &Cancel) -> Result<Listing> {
    if !archive.is_file() {
        return Err(Error::NotFound);
    }
    let (cp, cpa) = cp_args(archive);
    let mut a = args!["l", "-slt", "-sccUTF-8", "-bse2"];
    a.extend(cpa);
    a.push("--".into());
    a.push(archive.into());
    let out = eng.run(&a, pw, &quiet, cancel)?;
    let mut l = parse_listing(&String::from_utf8_lossy(&out.stdout));

    if paths::is_compressed_tar(archive) && l.entries.len() == 1 && !l.entries[0].d {
        let inner = eng.pipe(&tar_out(archive), &args!["l", "-slt", "-si", "-ttar", "-sccUTF-8", "-bse2"], &quiet, cancel);
        match inner {
            Ok(o) => {
                let outer = l.kind;
                l = parse_listing(&String::from_utf8_lossy(&o.stdout));
                l.kind = format!("tar.{}", outer.to_lowercase());
                l.editable = false;
            }
            Err(Error::Cancelled) => return Err(Error::Cancelled),
            Err(e @ (Error::Damaged | Error::MissingVolume)) => return Err(e),
            Err(_) => {} // named like one, but not a TAR inside: show it as it is
        }
    }

    l.codepage = cp;
    l.packed = paths::all_parts(archive).iter().filter_map(|p| std::fs::metadata(p).ok()).map(|m| m.len()).sum();
    l.total = l.entries.iter().map(|e| e.s).sum();
    l.encrypted = l.names_encrypted || l.entries.iter().any(|e| e.e);
    l.bomb = l.total > 2 << 30 && l.packed > 0 && l.total / l.packed > 200;
    if l.volumes > 1 {
        l.editable = false;
    }
    Ok(l)
}

/// Reads the `-slt` format: `Key = value` lines, a blank line between files.
fn parse_listing(text: &str) -> Listing {
    let mut l = Listing::default();
    let (head, body) = match text.find("\n----------") {
        Some(i) => (&text[..i], text[i + 1..].split_once('\n').map(|x| x.1).unwrap_or("")),
        None => (text, ""),
    };
    // With a split archive, the real archive's block is the last "--" one.
    l.names_encrypted = head.contains("Enter password");
    for block in head.split("\n--") {
        for line in block.lines() {
            let line = line.trim_end_matches('\r');
            if let Some((k, v)) = line.split_once(" = ") {
                match k {
                    "Type" if v != "Split" => l.kind = v.to_string(),
                    "Volumes" => l.volumes = l.volumes.max(v.trim().parse().unwrap_or(0)),
                    "Comment" => l.comment = v.trim_matches(['{', '}']).trim().to_string(),
                    "Method" => l.method = v.to_string(),
                    _ => {}
                }
            }
        }
    }
    l.editable = matches!(l.kind.as_str(), "zip" | "7z" | "tar" | "wim");

    let mut cur: Option<Entry> = None;
    let mut push = |e: Option<Entry>| {
        if let Some(mut e) = e {
            e.p = e.p.trim_end_matches('/').to_string();
            if !e.p.is_empty() {
                if !e.d {
                    e.r = risk::check(&e.p);
                }
                l.entries.push(e);
            }
        }
    };
    for line in body.lines() {
        let line = line.trim_end_matches('\r');
        let Some((k, v)) = line.split_once(" =") else { continue };
        let v = v.strip_prefix(' ').unwrap_or(v);
        if k == "Path" {
            push(cur.take());
            let p = if cfg!(windows) { v.replace('\\', "/") } else { v.to_string() };
            cur = Some(Entry { p, ..Default::default() });
            continue;
        }
        let Some(e) = cur.as_mut() else { continue };
        match k {
            "Folder" => e.d |= v == "+",
            "Attributes" => e.d |= v.starts_with('D') || v.split(' ').any(|x| x.starts_with('d') && x.len() == 10),
            "Size" => e.s = v.trim().parse().unwrap_or(0),
            "Packed Size" => e.k = v.trim().parse().unwrap_or(0),
            "Modified" => e.m = v.chars().take(16).collect(),
            "Encrypted" => e.e = v == "+",
            _ => {}
        }
    }
    push(cur.take());
    l
}

/// Checks a password quickly, on the smallest protected file.
pub fn check_password(eng: &Engine, archive: &Path, l: Option<&Listing>, pw: &str, cancel: &Cancel) -> Result<bool> {
    let own;
    let l = match l {
        Some(l) => l,
        None => match list(eng, archive, Some(pw), cancel) {
            Ok(x) => {
                own = x;
                &own
            }
            Err(Error::WrongPassword) => return Ok(false),
            Err(e) => return Err(e),
        },
    };
    let Some(e) = l.entries.iter().filter(|e| e.e && !e.d).min_by_key(|e| if e.s == 0 { u64::MAX } else { e.s }) else { return Ok(true) };
    match test(eng, archive, std::slice::from_ref(&e.p), Some(pw), &quiet, cancel) {
        Ok(_) => Ok(true),
        Err(Error::WrongPassword | Error::Damaged) => Ok(false),
        Err(e) => Err(e),
    }
}

/// Tests the whole archive (or some files) without writing anything.
pub fn test(eng: &Engine, archive: &Path, items: &[String], pw: Option<&str>, progress: Progress, cancel: &Cancel) -> Result<()> {
    let tmp = temp_stage()?;
    if paths::is_compressed_tar(archive) && items.is_empty() {
        // Reading the inner TAR to its end checks both layers.
        let r = eng.pipe(&tar_out(archive), &args!["t", "-si", "-ttar", "-bso0", "-bse2", "-bsp1", "-sccUTF-8"], progress, cancel);
        return match r {
            Err(Error::NotArchive | Error::Unsupported) => plain_test(eng, archive, items, pw, progress, cancel, tmp.path()),
            r => r.map(|_| ()),
        };
    }
    plain_test(eng, archive, items, pw, progress, cancel, tmp.path())
}

fn plain_test(eng: &Engine, archive: &Path, items: &[String], pw: Option<&str>, progress: Progress, cancel: &Cancel, tmp: &Path) -> Result<()> {
    let mut a = args!["t", "-bso0", "-bse2", "-bsp1", "-sccUTF-8", "-scsUTF-8", "-spd"];
    a.extend(cp_args(archive).1);
    a.push(archive.into());
    if !items.is_empty() {
        a.push(list_file(tmp, "items.txt", items.iter().map(|i| native(i)))?);
    }
    eng.run(&a, pw, progress, cancel).map(|_| ())
}

/// The first bytes of one file, for preview.
pub fn read(eng: &Engine, archive: &Path, item: &str, pw: Option<&str>, max: usize, cancel: &Cancel) -> Result<(Vec<u8>, bool)> {
    let tmp = temp_stage()?;
    let list = list_file(tmp.path(), "items.txt", [native(item)])?;
    if paths::is_compressed_tar(archive) {
        // Two processes: extract that file, then read it back.
        let out = tmp.path().join("out");
        let mut b = args!["x", "-si", "-ttar", "-y", "-bso0", "-bse2", "-sccUTF-8", "-scsUTF-8", "-spd", long("-o", &out)];
        b.push(list);
        eng.pipe(&tar_out(archive), &b, &quiet, cancel)?;
        use std::io::Read;
        let mut data = Vec::new();
        std::fs::File::open(out.join(native(item)))?.take(max as u64 + 1).read_to_end(&mut data)?;
        let cut = data.len() > max;
        data.truncate(max);
        return Ok((data, cut));
    }
    let mut a = args!["x", "-so", "-bso0", "-bse2", "-sccUTF-8", "-scsUTF-8", "-spd"];
    a.extend(cp_args(archive).1);
    a.push(archive.into());
    a.push(list);
    eng.read(&a, pw, max, cancel)
}

fn tops(entries: &[Entry]) -> BTreeSet<&str> {
    entries.iter().filter_map(|e| e.p.split('/').find(|s| !s.is_empty() && *s != ".")).collect()
}

/// Names Windows treats as the same file.
fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Where files go, and which single item (if any) sits on top there.
fn plan(l: &Listing, o: &ExtractOpts) -> (PathBuf, Option<String>) {
    let top = tops(&l.entries);
    let one = if top.len() == 1 { top.first().map(|s| s.to_string()) } else { None };
    let named = o.dest.join(paths::safe_name(&paths::stem(&o.archive)));
    let direct = match (&one, o.mode) {
        (_, Mode::Here) => true,
        (Some(_), Mode::Smart) => true,
        // The archive already holds a folder with its own name: no folder in a folder.
        (Some(t), Mode::Folder) => same_name(t, &paths::stem(&o.archive)) && l.entries.iter().any(|e| e.p != *t),
        _ => false,
    };
    if direct && o.mode != Mode::Here {
        let t = one.clone().unwrap_or_default();
        // Something with that name is already here: keep the two apart.
        if o.conflict == Conflict::Rename && paths::exists(&o.dest.join(native(&t))) {
            return (paths::unique(&named), one);
        }
    }
    if direct {
        return (o.dest.clone(), one);
    }
    (if o.conflict == Conflict::Rename { paths::unique(&named) } else { named }, one)
}

pub fn extract(eng: &Engine, o: &ExtractOpts, progress: Progress, cancel: &Cancel) -> Result<Extracted> {
    let pw = str_opt(&o.password);
    let l = list(eng, &o.archive, pw, cancel)?;
    if l.encrypted {
        // Find out before writing anything: 7-Zip leaves empty files behind otherwise.
        let Some(p) = pw else { return Err(Error::NeedPassword) };
        if !check_password(eng, &o.archive, Some(&l), p, cancel)? {
            return Err(Error::WrongPassword);
        }
    }
    let chosen = |e: &Entry| o.items.is_empty() || o.items.iter().any(|i| e.p == *i || e.p.strip_prefix(i.as_str()).is_some_and(|r| r.starts_with('/')));
    let need: u64 = l.entries.iter().filter(|e| chosen(e)).map(|e| e.s).sum();
    let files = l.entries.iter().filter(|e| !e.d && chosen(e)).count();
    std::fs::create_dir_all(&o.dest)?;
    if let Ok(free) = fs4::available_space(&o.dest) {
        if need > free {
            return Err(Error::DiskFull);
        }
    }

    if !o.items.is_empty() {
        return extract_items(eng, o, files, progress, cancel);
    }
    let (target, one) = plan(&l, o);
    let fresh = !paths::exists(&target);
    // In a folder that was already there, only what this job creates may be removed.
    let ours: Vec<PathBuf> = if fresh { vec![target.clone()] } else { tops(&l.entries).into_iter().map(|t| target.join(native(t))).filter(|p| !paths::exists(p)).collect() };
    let r = unpack(eng, &o.archive, &target, &[], o.conflict, pw, progress, cancel);
    let warnings = match r {
        Ok(w) => w,
        Err(e) => {
            // Half a folder is worse than none. A damaged archive is the
            // exception: what came out of it may be all there is.
            let left = ours.iter().find(|p| p.is_file() || std::fs::read_dir(p).is_ok_and(|mut d| d.next().is_some()));
            match left {
                Some(p) if e == Error::Damaged => return Err(Error::Partial(if p.is_dir() { p.clone() } else { target })),
                _ => ours.iter().for_each(|p| {
                    let _ = if p.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) };
                }),
            }
            return Err(e);
        }
    };
    let first = one.map(|t| target.join(native(&t))).filter(|p| paths::exists(p));
    let (folder, select) = match first {
        Some(p) if p.is_dir() => (p, None),
        Some(p) => (target, Some(p)),
        None => (target, None),
    };
    Ok(Extracted { folder, select, files, warnings })
}

#[allow(clippy::too_many_arguments)]
fn unpack(eng: &Engine, archive: &Path, target: &Path, items: &[String], conflict: Conflict, pw: Option<&str>, progress: Progress, cancel: &Cancel) -> Result<Vec<String>> {
    let tmp = temp_stage()?;
    let ao = match conflict {
        Conflict::Rename => "-aou",
        Conflict::Overwrite => "-aoa",
        Conflict::Skip => "-aos",
    };
    let mut a = args!["x", "-y", ao, "-bso0", "-bse2", "-bsp1", "-sccUTF-8", "-scsUTF-8", "-spd", long("-o", target)];
    // Files from the internet keep their mark, so Windows still warns about them.
    if cfg!(windows) {
        a.push("-snz".into());
    }
    let list = if items.is_empty() { None } else { Some(list_file(tmp.path(), "items.txt", items.iter().map(|i| native(i)))?) };
    if paths::is_compressed_tar(archive) {
        let mut b = a.clone();
        b.retain(|x| x != "-snz");
        b.extend(args!["-si", "-ttar"]);
        b.extend(list.clone());
        match eng.pipe(&tar_out(archive), &b, progress, cancel) {
            Err(Error::NotArchive | Error::Unsupported) => {}
            r => return r.map(|o| o.warnings),
        }
    }
    a.extend(cp_args(archive).1);
    a.push(archive.into());
    a.extend(list);
    eng.run(&a, pw, progress, cancel).map(|o| o.warnings)
}

fn extract_items(eng: &Engine, o: &ExtractOpts, files: usize, progress: Progress, cancel: &Cancel) -> Result<Extracted> {
    let stage = Stage::new(&o.dest)?;
    let warnings = unpack(eng, &o.archive, stage.path(), &o.items, Conflict::Overwrite, str_opt(&o.password), progress, cancel)?;
    let from = if o.base.is_empty() { stage.path().to_path_buf() } else { stage.path().join(native(&o.base)) };
    let mut moved = Vec::new();
    for e in std::fs::read_dir(&from)?.flatten() {
        cancel.check()?;
        moved.push(place(&e.path(), &o.dest.join(e.file_name()), o.conflict)?);
    }
    if moved.is_empty() {
        return Err(Error::Empty);
    }
    let select = moved.first().filter(|p| paths::exists(p)).cloned();
    Ok(Extracted { folder: o.dest.clone(), select, files, warnings })
}

/// Moves a file or folder into place, following the user's choice when the
/// name is taken. Folders are merged unless the choice is to keep both.
fn place(from: &Path, to: &Path, conflict: Conflict) -> Result<PathBuf> {
    if !paths::exists(to) {
        std::fs::rename(from, to)?;
        return Ok(to.to_path_buf());
    }
    match conflict {
        Conflict::Rename => {
            let to = paths::unique(to);
            std::fs::rename(from, &to)?;
            Ok(to)
        }
        _ if from.is_dir() && to.is_dir() => {
            for e in std::fs::read_dir(from)?.flatten() {
                place(&e.path(), &to.join(e.file_name()), conflict)?;
            }
            Ok(to.to_path_buf())
        }
        Conflict::Skip => Ok(to.to_path_buf()),
        // A file where a folder should go (or the other way round) is left alone.
        Conflict::Overwrite if from.is_dir() != to.is_dir() => {
            let to = paths::unique(to);
            std::fs::rename(from, &to)?;
            Ok(to)
        }
        Conflict::Overwrite => {
            std::fs::rename(from, to)?;
            Ok(to.to_path_buf())
        }
    }
}

// ---------------------------------------------------------------- editing

fn editable(eng: &Engine, archive: &Path, pw: Option<&str>, cancel: &Cancel) -> Result<Listing> {
    let l = list(eng, archive, pw, cancel)?;
    if !l.editable {
        return Err(Error::ReadOnly);
    }
    if l.encrypted {
        // A wrong password here would mix two passwords in one archive.
        let Some(p) = pw else { return Err(Error::NeedPassword) };
        if !check_password(eng, archive, Some(&l), p, cancel)? {
            return Err(Error::WrongPassword);
        }
    }
    Ok(l)
}

fn has(l: &Listing, path: &str) -> bool {
    l.entries.iter().any(|e| same_name(&e.p, path) || (e.p.len() > path.len() && e.p.is_char_boundary(path.len()) && same_name(&e.p[..path.len()], path) && e.p[path.len()..].starts_with('/')))
}

fn edit_args(cmd: &str, l: &Listing, archive: &Path) -> Vec<OsString> {
    let mut a = args![cmd, "-y", "-bso0", "-bse2", "-bsp1", "-sccUTF-8", "-scsUTF-8", "-spd"];
    a.extend(cp_args(archive).1);
    if l.kind == "zip" {
        a.push("-mcu=on".into());
    }
    if l.encrypted {
        a.push("-p".into());
        if l.kind == "zip" && cmd == "a" {
            a.push("-mem=AES256".into());
        }
        if l.kind == "7z" && l.names_encrypted {
            a.push("-mhe=on".into());
        }
    }
    a.push(archive.into());
    a
}

/// Adds files to `folder` inside the archive. Same names are replaced.
pub fn add(eng: &Engine, archive: &Path, folder: &str, sources: &[PathBuf], pw: Option<&str>, progress: Progress, cancel: &Cancel) -> Result<()> {
    let l = editable(eng, archive, pw, cancel)?;
    let folder = folder.trim_matches('/');
    let mut names = Vec::new();
    for s in sources {
        if !paths::exists(s) {
            return Err(Error::NotFound);
        }
        if paths::all_parts(archive).iter().any(|p| p == s) {
            return Err(Error::Duplicate); // an archive cannot be put inside itself
        }
        names.push(s.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or(Error::Unsupported)?);
    }
    let tmp = temp_stage()?;
    let pw = if l.encrypted { pw } else { None };
    let mut a = edit_args("a", &l, archive);
    if folder.is_empty() {
        a.push(list_file(tmp.path(), "add.txt", sources.iter().map(|s| s.to_string_lossy().into_owned()))?);
        return eng.run(&a, pw, progress, cancel).map(|_| ());
    }
    // 7-Zip adds to the top only, so new files go in under a private name and
    // are then moved to their folder. Work on a copy: both steps or neither.
    let stage = Stage::new(archive.parent().unwrap_or(Path::new(".")))?;
    let copy = stage.path().join(archive.file_name().ok_or(Error::NotFound)?);
    std::fs::copy(archive, &copy)?;
    let key = format!("napzip-{:x}", std::process::id());
    let hold = stage.path().join(&key);
    std::fs::create_dir(&hold)?;
    for (s, n) in sources.iter().zip(&names) {
        cancel.check()?;
        bring(s, &hold.join(n))?;
    }
    let last = a.len() - 1;
    a[last] = copy.clone().into();
    let old: Vec<String> = names.iter().map(|n| format!("{folder}/{n}")).filter(|p| l.entries.iter().any(|e| !e.d && same_name(&e.p, p))).collect();
    if !old.is_empty() {
        let mut d = edit_args("d", &l, &copy);
        d.push(list_file(tmp.path(), "old.txt", old.iter().map(|i| native(i)))?);
        eng.run(&d, pw, &quiet, cancel)?;
    }
    a.push(list_file(tmp.path(), "add.txt", [hold.to_string_lossy().into_owned()])?);
    eng.run(&a, pw, progress, cancel)?;
    let mut r = edit_args("rn", &l, &copy);
    r.push(list_file(tmp.path(), "rn.txt", [native(&key), native(folder)])?);
    eng.run(&r, pw, &quiet, cancel)?;
    cancel.check()?;
    std::fs::rename(&copy, archive)?;
    Ok(())
}

/// A hard link costs nothing; other disks need a copy.
fn bring(from: &Path, to: &Path) -> Result<()> {
    if from.is_dir() {
        std::fs::create_dir(to)?;
        for e in std::fs::read_dir(from)?.flatten() {
            bring(&e.path(), &to.join(e.file_name()))?;
        }
        return Ok(());
    }
    if std::fs::hard_link(from, to).is_err() {
        std::fs::copy(from, to)?;
    }
    Ok(())
}

pub fn delete(eng: &Engine, archive: &Path, items: &[String], pw: Option<&str>, progress: Progress, cancel: &Cancel) -> Result<()> {
    if items.is_empty() {
        return Ok(());
    }
    let l = editable(eng, archive, pw, cancel)?;
    let tmp = temp_stage()?;
    let mut a = edit_args("d", &l, archive);
    a.push(list_file(tmp.path(), "del.txt", items.iter().map(|i| native(i)))?);
    eng.run(&a, if l.encrypted { pw } else { None }, progress, cancel).map(|_| ())
}

/// Renames one file or folder, in the same place.
pub fn rename(eng: &Engine, archive: &Path, item: &str, name: &str, pw: Option<&str>, cancel: &Cancel) -> Result<String> {
    let l = editable(eng, archive, pw, cancel)?;
    let to = match item.rsplit_once('/') {
        Some((dir, _)) => format!("{dir}/{}", paths::safe_name(name)),
        None => paths::safe_name(name),
    };
    if to == item {
        return Ok(to);
    }
    if !same_name(&to, item) && has(&l, &to) {
        return Err(Error::Exists);
    }
    let tmp = temp_stage()?;
    let mut a = edit_args("rn", &l, archive);
    a.push(list_file(tmp.path(), "rn.txt", [native(item), native(&to)])?);
    eng.run(&a, if l.encrypted { pw } else { None }, &quiet, cancel)?;
    Ok(to)
}

// ---------------------------------------------------------------- undo

/// The archive as it was before an edit. 7-Zip writes a new file and swaps it
/// in, so a hard link keeps the old one without copying it.
pub struct Undo {
    archive: PathBuf,
    kept: PathBuf,
    stage: Stage,
    after: Option<(u64, std::time::SystemTime)>,
}

fn stamp(p: &Path) -> Option<(u64, std::time::SystemTime)> {
    std::fs::metadata(p).ok().and_then(|m| Some((m.len(), m.modified().ok()?)))
}

impl Undo {
    /// `None` when the disk cannot link and the archive is too big to copy.
    pub fn before(archive: &Path) -> Option<Undo> {
        let stage = Stage::new(archive.parent()?).ok()?;
        let kept = stage.path().join("before");
        if std::fs::hard_link(archive, &kept).is_err() {
            if std::fs::metadata(archive).ok()?.len() > 200 << 20 {
                return None;
            }
            std::fs::copy(archive, &kept).ok()?;
        }
        Some(Undo { archive: archive.into(), kept, stage, after: None })
    }
    /// Call when the edit is done: later changes by anyone else cancel the undo.
    pub fn done(&mut self) {
        self.after = stamp(&self.archive);
    }
    pub fn folder(&self) -> &Path {
        self.stage.path()
    }
    pub fn archive(&self) -> &Path {
        &self.archive
    }
    pub fn restore(self) -> Result<()> {
        if self.after.is_none() || stamp(&self.archive) != self.after {
            return Err(Error::NotFound);
        }
        std::fs::rename(&self.kept, &self.archive)?;
        Ok(())
    }
}
