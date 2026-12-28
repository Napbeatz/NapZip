//! NapZip — the desktop app: windows, jobs, saved passwords, Explorer menu.
//! Archive work itself is in `napzip_core`; the interface is in `src/`.

mod held;
mod vault;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use base64::Engine as _;
use napzip_core::archive::{self, Conflict, ExtractOpts, Extracted, Listing, Mode, Undo};
use napzip_core::create::{self, CreateOpts, Created};
use napzip_core::{Cancel, Engine, Error, names, paths, risk};
use serde::{Deserialize, Serialize};
use tauri::window::Color;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Window, WindowEvent};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_updater::{Update, UpdaterExt};

/// Window background before the page paints (matches the dark/light theme).
const BG: Color = Color(13, 19, 33, 255);
const BG_LIGHT: Color = Color(243, 246, 251, 255);

const REPO: &str = "https://github.com/Napbeatz/NapZip";

type Res<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn code(e: Error) -> String {
    e.code()
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Res<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(err)
}

// ---------------------------------------------------------------- shared state

struct App {
    engine: Engine,
    vault: vault::Vault,
    /// Passwords typed (or found) since the app started, by archive.
    session: Mutex<HashMap<PathBuf, String>>,
    jobs: Mutex<HashMap<String, Cancel>>,
    /// Files opened from inside archives.
    held: held::Held,
    /// The archive as it was before the last edit.
    undo: Mutex<Option<Undo>>,
    data: PathBuf,
}

impl App {
    fn known(&self, archive: &Path) -> Option<String> {
        self.session.lock().unwrap().get(archive).cloned()
    }
    fn know(&self, archive: &Path, pw: &str) {
        self.session.lock().unwrap().insert(archive.to_path_buf(), pw.to_string());
    }

    /// Runs an edit so that it can be undone. True when it can.
    fn edit<T>(&self, archive: &Path, f: impl FnOnce() -> Result<T, Error>) -> Result<Edited<T>, Error> {
        self.forget_undo();
        let mut before = Undo::before(archive);
        if let Some(u) = &before {
            hide(u.folder());
            // Removed at the next start if the app never gets to it.
            let _ = std::fs::create_dir_all(&self.data).and_then(|_| std::fs::write(self.data.join("undo.txt"), u.folder().to_string_lossy().as_bytes()));
        }
        let r = f()?;
        if let Some(u) = &mut before {
            u.done();
        }
        let undo = before.is_some();
        *self.undo.lock().unwrap() = before;
        Ok(Edited { value: r, undo })
    }
    fn forget_undo(&self) {
        drop(self.undo.lock().unwrap().take());
        let _ = std::fs::remove_file(self.data.join("undo.txt"));
    }

    /// Lists an archive, trying what we know: the password given before, then
    /// the saved ones. The second value is true when it is still locked.
    fn open(&self, archive: &Path, cancel: &Cancel) -> Result<(Listing, bool), Error> {
        let known = self.known(archive);
        let first = archive::list(&self.engine, archive, known.as_deref(), cancel);
        let locked = match &first {
            Ok(l) => l.encrypted && known.is_none(),
            Err(Error::NeedPassword | Error::WrongPassword) => true,
            Err(e) => return Err(e.clone()),
        };
        if !locked {
            return first.map(|l| (l, false));
        }
        for pw in self.vault.passwords() {
            cancel.check()?;
            if archive::check_password(&self.engine, archive, first.as_ref().ok(), &pw, cancel).unwrap_or(false) {
                self.know(archive, &pw);
                return archive::list(&self.engine, archive, Some(&pw), cancel).map(|l| (l, false));
            }
        }
        first.map(|l| (l, true))
    }

    /// The password for a job, or `needPassword` for the interface to ask.
    fn password(&self, archive: &Path, cancel: &Cancel) -> Result<Option<String>, Error> {
        if let Some(p) = self.known(archive) {
            return Ok(Some(p));
        }
        match self.open(archive, cancel)? {
            (_, true) => Err(Error::NeedPassword),
            _ => Ok(self.known(archive)),
        }
    }
}

#[derive(Serialize)]
struct Edited<T> {
    value: T,
    undo: bool,
}

#[cfg(windows)]
fn hide(p: &Path) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, SetFileAttributesW};
    let w: Vec<u16> = p.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: `w` is a null-terminated string that outlives the call.
    unsafe { SetFileAttributesW(w.as_ptr(), FILE_ATTRIBUTE_HIDDEN) };
}
#[cfg(not(windows))]
fn hide(_: &Path) {}

/// `7z.exe` ships next to the app. Never one found elsewhere on the computer.
fn find_engine(app: &AppHandle) -> PathBuf {
    if cfg!(not(windows)) {
        return std::env::var_os("NAPZIP_7Z").map(PathBuf::from).unwrap_or_else(|| "7zz".into());
    }
    let near = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("engine").join("7z.exe")));
    match near {
        Some(p) if p.is_file() => p,
        _ => app.path().resource_dir().map(|d| d.join("engine").join("7z.exe")).unwrap_or_else(|_| "7z.exe".into()),
    }
}

#[derive(Serialize, Clone)]
struct JobEvent<'a> {
    id: &'a str,
    pct: Option<u8>,
    file: &'a str,
}

/// Runs `f` as a job the interface can follow and stop.
async fn job<T: Send + 'static>(
    app: AppHandle,
    id: String,
    f: impl FnOnce(&App, &(dyn Fn(Option<u8>, &str) + Sync), &Cancel) -> Result<T, Error> + Send + 'static,
) -> Res<T> {
    let cancel = Cancel::default();
    app.state::<App>().jobs.lock().unwrap().insert(id.clone(), cancel.clone());
    blocking(move || {
        let st = app.state::<App>();
        let last = Mutex::new((Instant::now() - Duration::from_secs(1), None::<u8>));
        let progress = |pct: Option<u8>, file: &str| {
            let mut l = last.lock().unwrap();
            // Enough for a smooth bar; more would only keep the page busy.
            if l.0.elapsed() < Duration::from_millis(80) && l.1 == pct {
                return;
            }
            *l = (Instant::now(), pct);
            let _ = app.emit("job", JobEvent { id: &id, pct, file });
        };
        let r = f(&st, &progress, &cancel);
        st.jobs.lock().unwrap().remove(&id);
        r.map_err(code)
    })
    .await?
}

#[tauri::command]
fn cancel_job(state: State<'_, App>, id: String) {
    let c = state.jobs.lock().unwrap().get(&id).cloned();
    if let Some(c) = c {
        std::thread::spawn(move || c.cancel());
    }
}

// ---------------------------------------------------------------- reading archives

#[derive(Serialize)]
struct Opened {
    path: PathBuf,
    name: String,
    stem: String,
    /// `None` when even the names need a password.
    listing: Option<Listing>,
    locked: bool,
}

#[tauri::command]
async fn open_archive(app: AppHandle, id: String, path: PathBuf) -> Res<Opened> {
    job(app, id, move |st, _, cancel| {
        let (listing, locked) = match st.open(&path, cancel) {
            Ok((l, k)) => (Some(l), k),
            Err(Error::NeedPassword | Error::WrongPassword) => (None, true),
            Err(e) => return Err(e),
        };
        Ok(Opened { name: file_name(&path), stem: paths::stem(&path), path, listing, locked })
    })
    .await
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Checks a typed password and keeps it for this archive while the app is open.
#[tauri::command]
async fn unlock(app: AppHandle, id: String, path: PathBuf, password: String, save: bool) -> Res<bool> {
    job(app, id, move |st, _, cancel| {
        if !archive::check_password(&st.engine, &path, None, &password, cancel)? {
            return Ok(false);
        }
        st.know(&path, &password);
        if save {
            st.vault.add(&file_name(&path), &password).map_err(|_| Error::Failed("vault".into()))?;
        }
        Ok(true)
    })
    .await
}

#[derive(Serialize)]
struct Preview {
    kind: &'static str,
    data: String,
    cut: bool,
}

#[tauri::command]
async fn preview(app: AppHandle, id: String, path: PathBuf, item: String) -> Res<Preview> {
    job(app, id, move |st, _, cancel| {
        let ext = item.rsplit('.').next().unwrap_or("").to_lowercase();
        let image = match ext.as_str() {
            "png" => Some("image/png"),
            "jpg" | "jpeg" | "jfif" => Some("image/jpeg"),
            "gif" => Some("image/gif"),
            "webp" => Some("image/webp"),
            "bmp" => Some("image/bmp"),
            "ico" => Some("image/x-icon"),
            "avif" => Some("image/avif"),
            // As an image, an SVG cannot run scripts.
            "svg" => Some("image/svg+xml"),
            _ => None,
        };
        let pw = st.password(&path, cancel)?;
        let b64 = |d: &[u8]| base64::engine::general_purpose::STANDARD.encode(d);
        if image.is_some() || ext == "pdf" {
            let (d, cut) = archive::read(&st.engine, &path, &item, pw.as_deref(), 48 << 20, cancel)?;
            if cut {
                return Ok(Preview { kind: "big", data: String::new(), cut });
            }
            return Ok(match image {
                Some(m) => Preview { kind: "image", data: format!("data:{m};base64,{}", b64(&d)), cut },
                None => Preview { kind: "pdf", data: b64(&d), cut },
            });
        }
        let (d, cut) = archive::read(&st.engine, &path, &item, pw.as_deref(), 256 << 10, cancel)?;
        let utf16 = d.starts_with(&[0xFF, 0xFE]) || d.starts_with(&[0xFE, 0xFF]);
        if !utf16 && d.iter().take(8000).any(|b| *b == 0) {
            return Ok(Preview { kind: "none", data: String::new(), cut: false });
        }
        Ok(Preview { kind: "text", data: names::decode_text(&d), cut })
    })
    .await
}

/// Extracts one file to a temporary folder and opens it with its usual app.
#[tauri::command]
async fn open_item(app: AppHandle, id: String, path: PathBuf, item: String, confirmed: bool) -> Res<()> {
    if risk::runs(&item) && !confirmed {
        return Err("confirm".into());
    }
    let handle = app.clone();
    let file = job(app, id, move |st, progress, cancel| {
        let pw = st.password(&path, cancel)?;
        let n = SystemId::next();
        let dest = st.held.place(&n);
        let (archive, secret) = (path.clone(), pw.is_some());
        let base = item.rsplit_once('/').map(|x| x.0.to_string()).unwrap_or_default();
        let o = ExtractOpts { archive: path, dest: dest.clone(), password: pw, base, items: vec![item.clone()], ..Default::default() };
        archive::extract(&st.engine, &o, progress, cancel)?;
        let file = dest.join(item.rsplit('/').next().unwrap_or(&item));
        st.held.add(&n, &archive, &item, &file, secret);
        Ok(file)
    })
    .await?;
    handle.opener().open_path(file.to_string_lossy(), None::<&str>).map_err(|e| format!("failed:{e}"))
}

struct SystemId;
impl SystemId {
    fn next() -> String {
        static N: AtomicU64 = AtomicU64::new(1);
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        format!("{t:x}-{}", N.fetch_add(1, Ordering::Relaxed))
    }
}

/// Files opened from archives that were changed since.
#[tauri::command]
async fn held_changed(app: AppHandle) -> Res<Vec<held::Changed>> {
    blocking(move || app.state::<App>().held.changed()).await
}

/// Puts a changed file back in its archive, or saves it as `to`.
#[tauri::command]
async fn held_save(app: AppHandle, id: String, file: String, to: Option<PathBuf>) -> Res<Option<PathBuf>> {
    job(app, id, move |st, progress, cancel| {
        let work = st.held.place(&format!("{file}-up"));
        let r = (|| {
            let (path, item, copy, at) = st.held.copy(&file, &work)?;
            let saved = match to {
                Some(folder) => {
                    let to = paths::unique(&folder.join(copy.file_name().ok_or(Error::NotFound)?));
                    std::fs::copy(&copy, &to)?;
                    Some(to)
                }
                None => {
                    let folder = item.rsplit_once('/').map(|x| x.0).unwrap_or("");
                    let pw = st.password(&path, cancel)?;
                    st.forget_undo();
                    archive::add(&st.engine, &path, folder, &[copy], pw.as_deref(), progress, cancel)?;
                    None
                }
            };
            st.held.settle(&file, Some(at));
            Ok(saved)
        })();
        let _ = std::fs::remove_dir_all(work);
        r
    })
    .await
}

#[tauri::command]
fn held_ignore(state: State<'_, App>, file: String) {
    state.held.settle(&file, None);
}

// ---------------------------------------------------------------- jobs

#[derive(Serialize)]
struct Done<T> {
    #[serde(flatten)]
    result: T,
    /// The original should have gone to the Recycle Bin and could not: network
    /// drives have none.
    kept: bool,
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn extract(app: AppHandle, id: String, path: PathBuf, dest: Option<PathBuf>, mode: Mode, conflict: Conflict, items: Vec<String>, base: String, recycle: bool) -> Res<Done<Extracted>> {
    job(app, id, move |st, progress, cancel| {
        let dest = match dest {
            Some(d) => d,
            None => path.parent().ok_or(Error::NotFound)?.to_path_buf(),
        };
        let pw = st.password(&path, cancel)?;
        let whole = items.is_empty();
        let o = ExtractOpts { archive: path.clone(), dest, mode, conflict, password: pw, items, base };
        let r = archive::extract(&st.engine, &o, progress, cancel)?;
        // The archive is only put away when everything came out of it.
        let binned = recycle && whole && r.warnings.is_empty();
        let kept = binned && trash::delete_all(paths::all_parts(&path)).is_err();
        Ok(Done { result: r, kept })
    })
    .await
}

#[tauri::command]
async fn compress(app: AppHandle, id: String, opts: CreateOpts, recycle: bool) -> Res<Done<Created>> {
    job(app, id, move |st, progress, cancel| {
        let r = create::create_with(&st.engine, &opts, progress, cancel, &|old| trash::delete_all(old).is_ok())?;
        let kept = recycle && r.skipped.is_empty() && trash::delete_all(&opts.sources).is_err();
        if let Some(p) = opts.password.as_deref().filter(|p| !p.is_empty()) {
            st.know(&r.file, p);
        }
        Ok(Done { result: r, kept })
    })
    .await
}

#[tauri::command]
async fn convert(app: AppHandle, id: String, path: PathBuf, opts: CreateOpts) -> Res<Created> {
    job(app, id, move |st, progress, cancel| {
        let pw = st.password(&path, cancel)?;
        let r = create::convert(&st.engine, &path, pw, &opts, progress, cancel)?;
        if let Some(p) = opts.password.as_deref().filter(|p| !p.is_empty()) {
            st.know(&r.file, p);
        }
        Ok(r)
    })
    .await
}

#[tauri::command]
async fn test_archive(app: AppHandle, id: String, path: PathBuf) -> Res<()> {
    job(app, id, move |st, progress, cancel| {
        let pw = st.password(&path, cancel)?;
        archive::test(&st.engine, &path, &[], pw.as_deref(), progress, cancel)
    })
    .await
}

#[tauri::command]
async fn add_files(app: AppHandle, id: String, path: PathBuf, folder: String, sources: Vec<PathBuf>) -> Res<Edited<()>> {
    job(app, id, move |st, progress, cancel| {
        let pw = st.password(&path, cancel)?;
        st.edit(&path, || archive::add(&st.engine, &path, &folder, &sources, pw.as_deref(), progress, cancel))
    })
    .await
}

#[tauri::command]
async fn delete_items(app: AppHandle, id: String, path: PathBuf, items: Vec<String>) -> Res<Edited<()>> {
    job(app, id, move |st, progress, cancel| {
        let pw = st.password(&path, cancel)?;
        st.edit(&path, || archive::delete(&st.engine, &path, &items, pw.as_deref(), progress, cancel))
    })
    .await
}

#[tauri::command]
async fn rename_item(app: AppHandle, id: String, path: PathBuf, item: String, name: String) -> Res<Edited<String>> {
    job(app, id, move |st, _, cancel| {
        let pw = st.password(&path, cancel)?;
        st.edit(&path, || archive::rename(&st.engine, &path, &item, &name, pw.as_deref(), cancel))
    })
    .await
}

/// Brings back the archive as it was before its last edit.
#[tauri::command]
async fn undo_edit(app: AppHandle, path: PathBuf) -> Res<()> {
    blocking(move || {
        let st = app.state::<App>();
        let u = st.undo.lock().unwrap().take_if(|u| u.archive() == path);
        let r = u.ok_or(Error::NotFound).and_then(Undo::restore).map_err(code);
        st.forget_undo();
        r
    })
    .await?
}

/// The time to undo has passed.
#[tauri::command]
async fn undo_drop(app: AppHandle) -> Res<()> {
    blocking(move || app.state::<App>().forget_undo()).await
}

#[derive(Serialize, Clone)]
struct Hit {
    path: PathBuf,
    name: String,
    /// Matches in this archive (the first ones), and how many in all.
    items: Vec<archive::Entry>,
    count: usize,
    /// `locked` or an error code when it could not be searched.
    problem: Option<String>,
}

/// Looks for a file name inside many archives. Results arrive one by one.
#[tauri::command]
async fn search_archives(app: AppHandle, id: String, paths: Vec<PathBuf>, query: String) -> Res<usize> {
    let handle = app.clone();
    job(app, id, move |st, progress, cancel| {
        let words: Vec<String> = query.to_lowercase().split_whitespace().map(fold_arabic).collect();
        let mut found = 0;
        for (i, p) in paths.iter().enumerate() {
            cancel.check()?;
            progress(Some((i * 100 / paths.len()) as u8), &file_name(p));
            let (items, problem) = match st.open(p, cancel) {
                Ok((l, _)) => {
                    let v: Vec<_> = l
                        .entries
                        .into_iter()
                        .filter(|e| {
                            let n = fold_arabic(&e.p.rsplit('/').next().unwrap_or(&e.p).to_lowercase());
                            words.iter().all(|w| n.contains(w.as_str()))
                        })
                        .collect();
                    (v, None)
                }
                Err(Error::Cancelled) => return Err(Error::Cancelled),
                Err(Error::NeedPassword | Error::WrongPassword) => (vec![], Some("locked".to_string())),
                Err(e) => (vec![], Some(e.code())),
            };
            if items.is_empty() && problem.is_none() {
                continue;
            }
            let count = items.len();
            found += count;
            let _ = handle.emit("search-hit", Hit { path: p.clone(), name: file_name(p), items: items.into_iter().take(200).collect(), count, problem });
        }
        Ok(found)
    })
    .await
}

/// أ إ آ ا are the same letter when searching, and so are ة/ه, ى/ي/ئ and و/ؤ.
/// ٢٠٢٦ finds 2026.
fn fold_arabic(s: impl AsRef<str>) -> String {
    s.as_ref()
        .chars()
        .filter(|c| !matches!(c, '\u{064B}'..='\u{0652}' | '\u{0640}' | 'ء'))
        .map(|c| match c {
            'أ' | 'إ' | 'آ' => 'ا',
            'ة' => 'ه',
            'ى' | 'ئ' => 'ي',
            'ؤ' => 'و',
            '٠'..='٩' => (b'0' + (c as u32 - '٠' as u32) as u8) as char,
            '۰'..='۹' => (b'0' + (c as u32 - '۰' as u32) as u8) as char,
            c => c,
        })
        .collect()
}

// ---------------------------------------------------------------- files and folders

#[derive(Serialize)]
struct Dropped {
    archives: Vec<PathBuf>,
    /// Everything that was dropped, archives included.
    all: Vec<PathBuf>,
    /// Something other than archives is among them.
    other: bool,
    folders: bool,
}

/// Sorts dropped paths into archives to open and files to compress.
#[tauri::command]
async fn sort_paths(paths: Vec<PathBuf>) -> Res<Dropped> {
    blocking(move || {
        let is_arc = |p: &PathBuf| p.is_file() && paths::is_archive_name(p);
        Dropped {
            archives: paths.iter().filter(|p| is_arc(p) && !paths::is_later_part(p)).cloned().collect(),
            other: paths.iter().any(|p| !is_arc(p)),
            folders: paths.iter().any(|p| p.is_dir()),
            all: paths,
        }
    })
    .await
}

/// Every archive in these folders and their subfolders.
#[tauri::command]
async fn find_archives(paths: Vec<PathBuf>) -> Res<Vec<PathBuf>> {
    fn walk(d: &Path, depth: u32, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let Ok(t) = e.file_type() else { continue };
            let p = e.path();
            if t.is_dir() && depth < 12 {
                walk(&p, depth + 1, out);
            } else if t.is_file() && out.len() < 20_000 && paths::is_archive_name(&p) && !paths::is_later_part(&p) {
                out.push(p);
            }
        }
    }
    blocking(move || {
        let mut out = Vec::new();
        for p in paths {
            if p.is_dir() {
                walk(&p, 0, &mut out);
            } else if p.is_file() && !paths::is_later_part(&p) {
                out.push(p);
            }
        }
        out.sort();
        out.dedup();
        out
    })
    .await
}

#[derive(Serialize)]
struct Sources {
    size: u64,
    folder: PathBuf,
    /// Suggested archive name, without the ending.
    name: String,
}

fn suggest(paths: &[PathBuf]) -> (PathBuf, String) {
    let folder = paths.first().and_then(|p| p.parent()).map(Path::to_path_buf).unwrap_or_default();
    let name = match paths {
        [one] if one.is_dir() => file_name(one),
        [one] => one.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
        _ => file_name(&folder),
    };
    (folder, paths::safe_name(&name))
}

#[tauri::command]
async fn sources_info(paths: Vec<PathBuf>) -> Res<Sources> {
    blocking(move || {
        let (folder, name) = suggest(&paths);
        Sources { size: paths.iter().map(|p| create::size_of(p)).sum(), folder, name }
    })
    .await
}

/// Full path for a new archive; a free name when `free` is set.
#[tauri::command]
fn archive_path(folder: PathBuf, name: String, ext: String, free: bool) -> Res<PathBuf> {
    if !folder.is_absolute() || !ext.chars().all(|c| c.is_ascii_alphanumeric() || c == '.') {
        return Err("notFound".into());
    }
    let mut name = paths::safe_name(&name);
    let dot = format!(".{ext}");
    if name.to_lowercase().ends_with(&dot) {
        name.truncate(name.len() - dot.len());
    }
    let p = folder.join(format!("{name}{dot}"));
    Ok(if free { paths::unique_archive(&p) } else { p })
}

fn to_paths(v: Option<Vec<tauri_plugin_dialog::FilePath>>) -> Vec<PathBuf> {
    v.unwrap_or_default().into_iter().filter_map(|f| f.into_path().ok()).collect()
}

#[tauri::command]
async fn pick_files(window: WebviewWindow, title: String, archives: bool) -> Vec<PathBuf> {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut d = window.dialog().file().set_parent(&window).set_title(title);
    if archives {
        d = d.add_filter("NapZip", &["zip", "7z", "rar", "tar", "gz", "tgz", "bz2", "xz", "txz", "zst", "iso", "cab", "001", "wim", "arj", "lzh", "lzma", "tbz2", "tzst"]).add_filter("*", &["*"]);
    }
    d.pick_files(move |f| {
        let _ = tx.send(f);
    });
    blocking(move || to_paths(rx.recv().ok().flatten())).await.unwrap_or_default()
}

#[tauri::command]
async fn pick_folders(window: WebviewWindow, title: String, start: Option<PathBuf>, many: bool) -> Vec<PathBuf> {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut d = window.dialog().file().set_parent(&window).set_title(title);
    if let Some(s) = start.filter(|s| s.is_dir()) {
        d = d.set_directory(s);
    }
    if many {
        d.pick_folders(move |f| {
            let _ = tx.send(f);
        });
    } else {
        d.pick_folder(move |f| {
            let _ = tx.send(f.map(|f| vec![f]));
        });
    }
    blocking(move || to_paths(rx.recv().ok().flatten())).await.unwrap_or_default()
}

/// Shows a folder, or a file selected in its folder.
#[tauri::command]
fn reveal(app: AppHandle, path: PathBuf) -> Res<()> {
    if !path.exists() {
        return Err("notFound".into());
    }
    if path.is_dir() {
        app.opener().open_path(path.to_string_lossy(), None::<&str>).map_err(err)
    } else {
        app.opener().reveal_item_in_dir(&path).map_err(err)
    }
}

#[tauri::command]
fn open_link(app: AppHandle, url: String) -> Res<()> {
    if url != REPO && !url.starts_with(&format!("{REPO}/")) && url != "https://www.7-zip.org" {
        return Err("blocked".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(err)
}

/// Windows only lets the user choose default apps, on this Settings page.
#[tauri::command]
fn default_apps(app: AppHandle) -> Res<()> {
    app.opener().open_url("ms-settings:defaultapps?registeredAppUser=NapZip", None::<&str>).map_err(err)
}

// ---------------------------------------------------------------- saved passwords

#[tauri::command]
fn vault_list(state: State<'_, App>) -> Vec<vault::Shown> {
    state.vault.list()
}
#[tauri::command]
fn vault_add(state: State<'_, App>, label: String, password: String) -> Res<()> {
    state.vault.add(&label, &password)
}
/// Said once: the saved passwords came from the copy, or could not be read.
#[tauri::command]
fn vault_trouble(state: State<'_, App>) -> Option<&'static str> {
    state.vault.trouble()
}
#[tauri::command]
fn vault_remove(state: State<'_, App>, id: u64) -> Res<()> {
    state.vault.remove(id)
}

// ---------------------------------------------------------------- windows and Explorer commands

#[derive(Serialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
enum Verb {
    Open,
    /// Compress with options, in the main window.
    Compress,
    /// These run in the small window.
    Here,
    Folder,
    Zip,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
struct Task {
    verb: Verb,
    paths: Vec<PathBuf>,
}

fn parse_args(args: &[String], cwd: &Path) -> Task {
    let mut verb = Verb::Open;
    let mut paths = Vec::new();
    for a in args.iter().skip(1) {
        match a.as_str() {
            "--here" => verb = Verb::Here,
            "--folder" => verb = Verb::Folder,
            "--zip" => verb = Verb::Zip,
            "--compress" => verb = Verb::Compress,
            a if a.starts_with("--") => {}
            a => {
                let p = PathBuf::from(a);
                let p = if p.is_absolute() { p } else { cwd.join(p) };
                if p.exists() {
                    paths.push(p);
                }
            }
        }
    }
    Task { verb, paths }
}

/// Explorer starts the app once per selected file. Files that arrive together
/// with the same command are gathered into one task.
#[derive(Default)]
struct Inbox {
    gathering: Mutex<Vec<Task>>,
    stamp: AtomicU64,
    main: Mutex<Vec<Task>>,
    quick: Mutex<Vec<Task>>,
}

const GATHER: Duration = Duration::from_millis(450);

fn receive(app: &AppHandle, t: Task) {
    let inbox = app.state::<Inbox>();
    {
        let mut g = inbox.gathering.lock().unwrap();
        match g.iter_mut().find(|x| x.verb == t.verb) {
            Some(x) => x.paths.extend(t.paths),
            None => g.push(t),
        }
    }
    let mine = inbox.stamp.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(GATHER);
        let inbox = app.state::<Inbox>();
        if inbox.stamp.load(Ordering::SeqCst) == mine {
            let tasks = std::mem::take(&mut *inbox.gathering.lock().unwrap());
            deliver(&app, tasks);
        }
    });
}

fn deliver(app: &AppHandle, tasks: Vec<Task>) {
    let inbox = app.state::<Inbox>();
    let (quick, main): (Vec<_>, Vec<_>) = tasks.into_iter().partition(|t| matches!(t.verb, Verb::Here | Verb::Folder | Verb::Zip));
    let has_quick = quick.iter().any(|t| !t.paths.is_empty());
    let has_main = !main.is_empty();
    inbox.quick.lock().unwrap().extend(quick.into_iter().filter(|t| !t.paths.is_empty()));
    inbox.main.lock().unwrap().extend(main.into_iter().filter(|t| !t.paths.is_empty()));
    if has_quick {
        show_window(app, "quick");
        let _ = app.emit_to("quick", "tasks", ());
    }
    if has_main || !has_quick {
        show_window(app, "main");
        let _ = app.emit_to("main", "tasks", ());
    }
}

/// The page takes its waiting tasks when it is ready, and when told of new ones.
#[tauri::command]
fn take_tasks(window: WebviewWindow, inbox: State<'_, Inbox>) -> Vec<Task> {
    std::mem::take(&mut *if window.label() == "quick" { inbox.quick.lock().unwrap() } else { inbox.main.lock().unwrap() })
}

fn show_window(app: &AppHandle, label: &str) {
    if let Some(w) = app.get_webview_window(label) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let quick = label == "quick";
    let b = WebviewWindowBuilder::new(app, label, WebviewUrl::App(if quick { "quick.html" } else { "index.html" }.into()))
        .title("NapZip")
        .visible(false)
        .decorations(false)
        .shadow(true)
        .center()
        .background_color(BG);
    let b = if quick { b.inner_size(480.0, 236.0).resizable(false).maximizable(false) } else { b.inner_size(1240.0, 800.0).min_inner_size(760.0, 540.0) };
    if let Ok(w) = b.build() {
        if !quick {
            place_apply(&w);
        }
        // Safety net: show the window even if the page never reports ready.
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(2500));
            if !w.is_visible().unwrap_or(true) {
                let _ = w.show();
                let _ = w.set_focus();
            }
        });
    }
}

/// The page is ready: show the window now so it never flashes white.
#[tauri::command]
fn app_ready(window: WebviewWindow, dark: bool) {
    let _ = window.set_background_color(Some(if dark { BG } else { BG_LIGHT }));
    let _ = window.show();
    let _ = window.set_focus();
}

#[tauri::command]
fn window_theme(window: WebviewWindow, dark: bool) {
    let _ = window.set_background_color(Some(if dark { BG } else { BG_LIGHT }));
}

// ---------------------------------------------------------------- the main window's place

/// The size kept is the one from before it was maximized.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct Place {
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    max: bool,
}
#[derive(Default)]
struct WinPlace(Mutex<Option<Place>>);

fn place_now(w: &Window) -> Option<Place> {
    let (o, z) = (w.outer_position().ok()?, w.inner_size().ok()?);
    Some(Place { x: o.x, y: o.y, w: z.width, h: z.height, max: false })
}

/// No place saved, or its screen is gone: the window opens in the middle.
fn place_apply(w: &WebviewWindow) {
    let app = w.app_handle();
    let saved: Option<Place> = std::fs::read(app.state::<App>().data.join("window.json")).ok().and_then(|t| serde_json::from_slice(&t).ok());
    let on_screen = |p: &Place| {
        // The middle of the title bar must be reachable, to drag the window by it.
        let (cx, cy) = (p.x + p.w as i32 / 2, p.y + 20);
        w.available_monitors().unwrap_or_default().iter().any(|m| {
            let (o, z) = (m.position(), m.size());
            cx >= o.x && cx < o.x + z.width as i32 && cy >= o.y && cy < o.y + z.height as i32
        })
    };
    let place = match saved.filter(|p| p.w >= 400 && p.h >= 300 && on_screen(p)) {
        Some(p) => {
            let _ = w.set_position(PhysicalPosition::new(p.x, p.y));
            let _ = w.set_size(PhysicalSize::new(p.w, p.h));
            if p.max {
                let _ = w.maximize();
            }
            Some(p)
        }
        None => place_now(&w.as_ref().window()),
    };
    *app.state::<WinPlace>().0.lock().unwrap() = place;
}

fn place_event(w: &Window, event: &WindowEvent) {
    match event {
        WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
            if !w.is_visible().unwrap_or(false) || w.is_minimized().unwrap_or(true) {
                return;
            }
            // Ask the window first: the lock is not held while talking to it.
            let max = w.is_maximized().unwrap_or(false);
            let now = if max { None } else { place_now(w) };
            let state = w.app_handle().state::<WinPlace>();
            let mut last = state.0.lock().unwrap();
            if let Some(p) = now {
                *last = Some(p);
            } else if let (true, Some(p)) = (max, last.as_mut()) {
                p.max = true;
            }
        }
        WindowEvent::Destroyed => {
            let last = *w.app_handle().state::<WinPlace>().0.lock().unwrap();
            if let Some(p) = last {
                let data = &w.app_handle().state::<App>().data;
                let _ = std::fs::create_dir_all(data).and_then(|_| std::fs::write(data.join("window.json"), serde_json::to_vec(&p).unwrap_or_default()));
            }
        }
        _ => {}
    }
}

// ---------------------------------------------------------------- closing

/// The page was asked about closing, and is handling it.
static ASKED: AtomicBool = AtomicBool::new(false);

/// A page that does not answer must not keep the window open.
fn close_asked(w: &Window) {
    ASKED.store(false, Ordering::SeqCst);
    let _ = w.emit_to(w.label(), "close-asked", ());
    let w = w.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(1500));
        if !ASKED.load(Ordering::SeqCst) {
            let _ = w.destroy();
        }
    });
}

#[tauri::command]
fn close_seen() {
    ASKED.store(true, Ordering::SeqCst);
}

/// Stops the window's own jobs, waits until they have cleaned up, then closes it.
#[tauri::command]
async fn close_now(app: AppHandle, window: WebviewWindow) -> Res<()> {
    let mine = if window.label() == "quick" { 'q' } else { 'm' };
    blocking(move || {
        let jobs = || -> Vec<Cancel> { app.state::<App>().jobs.lock().unwrap().iter().filter(|(id, _)| id.starts_with(mine)).map(|(_, c)| c.clone()).collect() };
        jobs().iter().for_each(Cancel::cancel);
        for _ in 0..60 {
            if jobs().is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    })
    .await?;
    window.destroy().map_err(err)
}

/// From the small window: continue in the full one.
#[tauri::command]
async fn open_in_main(app: AppHandle, paths: Vec<PathBuf>) {
    deliver(&app, vec![Task { verb: Verb::Open, paths }]);
}

// ---------------------------------------------------------------- updates

#[derive(Default)]
struct PendingUpdate(Mutex<Option<Update>>);
static AUTO_CHECKED: AtomicBool = AtomicBool::new(false);

#[derive(Serialize)]
struct UpdateInfo {
    version: String,
    /// The changelog of the new version.
    notes: String,
}

#[tauri::command]
async fn check_update(app: AppHandle, pending: State<'_, PendingUpdate>, auto: bool) -> Res<Option<UpdateInfo>> {
    if auto && AUTO_CHECKED.swap(true, Ordering::SeqCst) {
        return Ok(None);
    }
    let update = app.updater().map_err(err)?.check().await.map_err(err)?;
    let info = update.as_ref().map(|u| UpdateInfo { version: u.version.clone(), notes: u.body.clone().unwrap_or_default() });
    *pending.0.lock().unwrap() = update;
    Ok(info)
}

#[tauri::command]
async fn install_update(app: AppHandle, window: WebviewWindow, pending: State<'_, PendingUpdate>) -> Res<()> {
    // Installing closes the app: never in the middle of someone's archive.
    if !app.state::<App>().jobs.lock().unwrap().is_empty() {
        return Err("working".into());
    }
    let update = pending.0.lock().unwrap().take().ok_or("noupdate")?;
    let mut done: u64 = 0;
    let w = window.clone();
    let result = update
        .download_and_install(
            move |chunk, total| {
                done += chunk as u64;
                let _ = w.emit("update-progress", (done, total.unwrap_or(0)));
            },
            || {},
        )
        .await;
    if let Err(e) = result {
        *pending.0.lock().unwrap() = Some(update);
        return Err(err(e));
    }
    window.app_handle().restart();
}

// ---------------------------------------------------------------- start

pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    let cwd = std::env::current_dir().unwrap_or_default();

    tauri::Builder::default()
        // Must come first: a second launch (another file opened) is handed to this one.
        .plugin(tauri_plugin_single_instance::init(|app, argv, cwd| receive(app, parse_args(&argv, Path::new(&cwd)))))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Inbox::default())
        .manage(PendingUpdate::default())
        .manage(WinPlace::default())
        .setup(move |app| {
            let h = app.handle();
            let held = held::Held::new(std::env::temp_dir().join("NapZip-open"));
            held.start();
            let data = h.path().app_local_data_dir().unwrap_or_else(|_| std::env::temp_dir().join("NapZip-data"));
            // A copy kept for undoing, if the app was stopped before removing it.
            if let Ok(p) = std::fs::read_to_string(data.join("undo.txt")) {
                let p = PathBuf::from(p);
                if p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(".napzip-")) {
                    let _ = std::fs::remove_dir_all(p);
                }
                let _ = std::fs::remove_file(data.join("undo.txt"));
            }
            app.manage(App {
                engine: Engine::new(find_engine(h)),
                vault: vault::Vault::open(data.join("passwords.bin")),
                session: Mutex::default(),
                jobs: Mutex::default(),
                held,
                undo: Mutex::default(),
                data,
            });
            let first = parse_args(&args, &cwd);
            if first.paths.is_empty() {
                show_window(h, "main");
            } else {
                receive(h, first);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            cancel_job,
            open_archive,
            unlock,
            preview,
            open_item,
            held_changed,
            held_save,
            held_ignore,
            extract,
            compress,
            convert,
            test_archive,
            add_files,
            delete_items,
            rename_item,
            undo_edit,
            undo_drop,
            search_archives,
            sort_paths,
            find_archives,
            sources_info,
            archive_path,
            pick_files,
            pick_folders,
            reveal,
            open_link,
            default_apps,
            vault_list,
            vault_add,
            vault_remove,
            vault_trouble,
            take_tasks,
            app_ready,
            window_theme,
            open_in_main,
            close_seen,
            close_now,
            check_update,
            install_update
        ])
        .on_window_event(|w, e| {
            if w.label() == "main" {
                place_event(w, e);
            }
            // The page decides: there may be a job running, or a file to save.
            if let WindowEvent::CloseRequested { api, .. } = e {
                api.prevent_close();
                close_asked(w);
            }
        })
        .build(tauri::generate_context!())
        .expect("error while running NapZip")
        .run(|app, e| {
            if let tauri::RunEvent::Exit = e {
                let st = app.state::<App>();
                // Stopped cleanly: no half-written files.
                let jobs: Vec<Cancel> = st.jobs.lock().unwrap().values().cloned().collect();
                jobs.iter().for_each(Cancel::cancel);
                if !jobs.is_empty() {
                    std::thread::sleep(Duration::from_millis(400));
                }
                st.forget_undo();
                st.held.close();
            }
        });
}

/// Used by the engine check in the tests below.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explorer_commands() {
        let d = std::env::temp_dir();
        let me = d.to_string_lossy().into_owned();
        let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(parse_args(&v(&["NapZip", "--here", &me]), &d), Task { verb: Verb::Here, paths: vec![d.clone()] });
        assert_eq!(parse_args(&v(&["NapZip", "--compress", &me, "no-such-file"]), &d).paths.len(), 1);
        assert_eq!(parse_args(&v(&["NapZip"]), &d), Task { verb: Verb::Open, paths: vec![] });
    }

    #[test]
    fn arabic_search() {
        assert_eq!(fold_arabic("إدارةُ الأولى"), "اداره الاولي");
        assert_eq!(fold_arabic("شؤون ملء ٢٠٢٦ ۷"), "شوون مل 2026 7");
        assert_eq!(fold_arabic("رئيس"), fold_arabic("رييس"));
    }

    #[test]
    fn suggested_names() {
        assert_eq!(suggest(&["/a/b/x.docx".into()]).1, "x");
        assert_eq!(suggest(&["/a/خطابات/x.docx".into(), "/a/خطابات/y.docx".into()]).1, "خطابات");
    }
}
