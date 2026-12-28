//! Making archives, and converting from one format to another.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::archive::{self, Conflict, ExtractOpts, Mode, list_file, temp_stage};
use crate::args;
use crate::engine::{Cancel, Engine, Error, Progress, Result, quiet};
use crate::paths::{self, Stage};

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CreateOpts {
    pub sources: Vec<PathBuf>,
    pub dest: PathBuf,
    /// `zip`, `7z`, `tar` or `tar.gz`
    pub format: String,
    /// 0 (store) to 9 (smallest)
    pub level: u8,
    pub password: Option<String>,
    /// Hide file names too (7z only).
    pub hide_names: bool,
    /// Split into parts of this many bytes; 0 = one file.
    pub volume: u64,
    pub overwrite: bool,
    /// Read the result back before calling it done.
    pub verify: bool,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Created {
    /// First (or only) file.
    pub file: PathBuf,
    pub parts: usize,
    pub size: u64,
    pub source_size: u64,
    /// Files that could not be read and were left out.
    pub skipped: Vec<String>,
    /// The archive it replaced is in the Recycle Bin.
    pub binned: bool,
}

pub fn size_of(p: &Path) -> u64 {
    let Ok(m) = std::fs::symlink_metadata(p) else { return 0 };
    if m.is_dir() {
        std::fs::read_dir(p).map(|r| r.flatten().map(|e| size_of(&e.path())).sum()).unwrap_or(0)
    } else {
        m.len()
    }
}

pub fn create(eng: &Engine, o: &CreateOpts, progress: Progress, cancel: &Cancel) -> Result<Created> {
    create_with(eng, o, progress, cancel, &|_| false)
}

/// `put_away` gets the files being replaced, once the new archive is ready. It
/// returns true when it moved them somewhere safe (the Recycle Bin).
pub fn create_with(eng: &Engine, o: &CreateOpts, progress: Progress, cancel: &Cancel, put_away: &dyn Fn(&[PathBuf]) -> bool) -> Result<Created> {
    if o.sources.is_empty() {
        return Err(Error::Empty);
    }
    if o.sources.iter().any(|s| !paths::exists(s)) {
        return Err(Error::NotFound);
    }
    let pw = o.password.as_deref().filter(|p| !p.is_empty());
    if pw.is_some() && !matches!(o.format.as_str(), "zip" | "7z") {
        return Err(Error::Unsupported);
    }
    if o.format == "zip" && pw.is_some_and(|p| !p.bytes().all(|b| (0x20..0x7f).contains(&b))) {
        return Err(Error::PasswordChars);
    }
    let dir = o.dest.parent().ok_or(Error::NotFound)?;
    let name = o.dest.file_name().ok_or(Error::NotFound)?.to_owned();
    let first = paths::with_suffix(&o.dest, ".001");
    if !o.overwrite && (paths::exists(&o.dest) || paths::exists(&first)) {
        return Err(Error::Exists);
    }
    if o.sources.iter().any(|s| *s == o.dest) {
        return Err(Error::Duplicate);
    }

    // Built in a private folder and moved into place when complete, so a
    // cancelled or failed job never leaves half an archive or harms an old one.
    let stage = Stage::new(dir)?;
    let tmp = temp_stage()?;
    let out = stage.path().join(&name);
    let list = list_file(tmp.path(), "src.txt", o.sources.iter().map(|s| s.to_string_lossy().into_owned()))?;
    let common = || {
        let mut a = args!["a", "-y", "-bse2", "-sccUTF-8", "-scsUTF-8", "-spd", "-ssw"];
        // When the source folder holds the destination, skip our own work folder.
        if let Some(n) = stage.path().file_name() {
            a.push(format!("-xr!{}", n.to_string_lossy()).into());
        }
        a
    };
    let level = o.level.min(9);
    let result = if o.format == "tar.gz" {
        let inner = format!("-si{}.tar", paths::stem(&o.dest));
        let mut a = common();
        a.extend(args!["-ttar", "-so", "-bso0", "-bsp0", "napzip"]);
        a.push(list);
        let mut b = args!["a", "-y", "-tgzip", inner, format!("-mx={}", level.max(1)), "-bso0", "-bse2", "-bsp1", "-sccUTF-8"];
        if o.volume > 0 {
            b.push(format!("-v{}b", o.volume).into());
        }
        b.push(out.clone().into());
        eng.pipe(&a, &b, progress, cancel)?
    } else {
        let mut a = common();
        a.extend(args!["-bso0", "-bsp1", format!("-t{}", o.format)]);
        match o.format.as_str() {
            "zip" => a.extend(args![format!("-mx={level}"), "-mcu=on"]),
            "7z" => a.push(format!("-mx={level}").into()),
            "tar" => {}
            _ => return Err(Error::Unsupported),
        }
        if pw.is_some() {
            a.push("-p".into());
            if o.format == "zip" {
                a.push("-mem=AES256".into());
            } else if o.hide_names {
                a.push("-mhe=on".into());
            }
        }
        if o.volume > 0 {
            a.push(format!("-v{}b", o.volume).into());
        }
        a.push(out.clone().into());
        a.push(list);
        eng.run(&a, pw, progress, cancel)?
    };

    let mut parts: Vec<PathBuf> = std::fs::read_dir(stage.path())?.flatten().map(|e| e.path()).collect();
    parts.sort();
    if parts.is_empty() {
        return Err(Error::Empty);
    }
    // It all fit in one part: no need for a ".001" ending.
    if parts.len() == 1 && parts[0] != out {
        std::fs::rename(&parts[0], &out)?;
        parts = vec![out.clone()];
    }
    if o.verify {
        progress(None, "");
        archive::test(eng, &parts[0], &[], pw, &quiet, cancel)?;
    }
    cancel.check()?;
    let mut old: Vec<PathBuf> = Vec::new();
    if o.overwrite {
        for p in [&o.dest, &first].into_iter().filter(|p| paths::exists(p)).flat_map(|p| paths::all_parts(p)) {
            if !old.contains(&p) {
                old.push(p);
            }
        }
    }
    // The old archive leaves its place only now, and comes back if the new one cannot take it.
    let binned = !old.is_empty() && put_away(&old);
    let aside = Stage::new(dir)?;
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    let size = parts.iter().map(|p| size_of(p)).sum();
    let mut done = Vec::new();
    let swap = || -> Result<()> {
        for p in old.iter().filter(|p| paths::exists(p)) {
            let to = aside.path().join(p.file_name().unwrap());
            std::fs::rename(p, &to)?;
            moved.push((to, p.clone()));
        }
        for p in &parts {
            let to = dir.join(p.file_name().unwrap());
            std::fs::rename(p, &to)?;
            done.push(to);
        }
        Ok(())
    };
    let swapped = { let mut swap = swap; swap() };
    if let Err(e) = swapped {
        done.iter().for_each(|p| {
            let _ = std::fs::remove_file(p);
        });
        for (from, to) in &moved {
            let _ = std::fs::rename(from, to);
        }
        return Err(e);
    }
    Ok(Created {
        file: done[0].clone(),
        parts: done.len(),
        size,
        source_size: o.sources.iter().map(|s| size_of(s)).sum(),
        skipped: result.warnings,
        binned,
    })
}

/// Same content, another format. The original stays as it is.
pub fn convert(eng: &Engine, archive_path: &Path, password: Option<String>, to: &CreateOpts, progress: Progress, cancel: &Cancel) -> Result<Created> {
    let dir = to.dest.parent().ok_or(Error::NotFound)?;
    if !to.overwrite && (paths::exists(&to.dest) || paths::exists(&paths::with_suffix(&to.dest, ".001"))) {
        return Err(Error::Exists);
    }
    let stage = Stage::new(dir)?;
    let half = |from: u8| move |p: Option<u8>, f: &str| progress(p.map(|p| from + p / 2), f);
    archive::extract(
        eng,
        &ExtractOpts { archive: archive_path.into(), dest: stage.path().into(), mode: Mode::Here, conflict: Conflict::Rename, password, ..Default::default() },
        &half(0),
        cancel,
    )
    .map_err(|e| if matches!(e, Error::Partial(_)) { Error::Damaged } else { e })?;
    let sources: Vec<PathBuf> = std::fs::read_dir(stage.path())?.flatten().map(|e| e.path()).collect();
    if sources.is_empty() {
        return Err(Error::Empty);
    }
    create(eng, &CreateOpts { sources, ..to.clone() }, &half(50), cancel)
}
