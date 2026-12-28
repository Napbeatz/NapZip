//! Runs 7-Zip: passes the password privately, reports progress, can be cancelled.

use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    NeedPassword,
    WrongPassword,
    /// ZIP passwords can only hold English letters, digits and symbols.
    PasswordChars,
    NotArchive,
    Damaged,
    /// Damaged, but part of it came out and is here.
    Partial(PathBuf),
    MissingVolume,
    Unsupported,
    DiskFull,
    Denied,
    Busy,
    Duplicate,
    Exists,
    NotFound,
    ReadOnly,
    Empty,
    Cancelled,
    NoEngine,
    Failed(String),
}

impl Error {
    /// Short code the interface turns into a sentence.
    pub fn code(&self) -> String {
        match self {
            Error::NeedPassword => "needPassword",
            Error::WrongPassword => "wrongPassword",
            Error::PasswordChars => "passwordChars",
            Error::NotArchive => "notArchive",
            Error::Damaged => "damaged",
            Error::MissingVolume => "missingVolume",
            Error::Unsupported => "unsupported",
            Error::DiskFull => "diskFull",
            Error::Denied => "denied",
            Error::Busy => "busy",
            Error::Duplicate => "duplicate",
            Error::Exists => "exists",
            Error::NotFound => "notFound",
            Error::ReadOnly => "readOnly",
            Error::Empty => "empty",
            Error::Cancelled => "cancelled",
            Error::NoEngine => "noEngine",
            Error::Partial(p) => return format!("partial:{}", p.display()),
            Error::Failed(m) => return format!("failed:{m}"),
        }
        .to_string()
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.code())
    }
}
impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        use std::io::ErrorKind as K;
        match e.kind() {
            K::NotFound => Error::NotFound,
            K::PermissionDenied => Error::Denied,
            K::AlreadyExists => Error::Exists,
            K::StorageFull => Error::DiskFull,
            _ => match e.raw_os_error() {
                #[cfg(windows)]
                Some(32) | Some(33) => Error::Busy,
                _ => Error::Failed(e.to_string()),
            },
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Percent done and the file being worked on (either may be unknown).
pub type Progress<'a> = &'a (dyn Fn(Option<u8>, &str) + Sync);
pub fn quiet(_: Option<u8>, _: &str) {}

/// Shared stop button for one job.
#[derive(Clone, Default)]
pub struct Cancel {
    flag: Arc<AtomicBool>,
    children: Arc<Mutex<Vec<Arc<Mutex<Child>>>>>,
}

impl Cancel {
    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
        for c in self.children.lock().unwrap().iter() {
            let _ = c.lock().unwrap().kill();
        }
    }
    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }
    pub fn check(&self) -> Result<()> {
        if self.is_cancelled() { Err(Error::Cancelled) } else { Ok(()) }
    }
    fn add(&self, c: &Arc<Mutex<Child>>) {
        self.children.lock().unwrap().push(c.clone());
        // Cancelled between the check and the start: stop it right away.
        if self.is_cancelled() {
            let _ = c.lock().unwrap().kill();
        }
    }
    fn remove(&self, c: &Arc<Mutex<Child>>) {
        self.children.lock().unwrap().retain(|x| !Arc::ptr_eq(x, c));
    }
}

pub struct Output {
    pub stdout: Vec<u8>,
    /// Files 7-Zip skipped or complained about while still finishing the job.
    pub warnings: Vec<String>,
}

#[derive(Clone)]
pub struct Engine {
    exe: PathBuf,
}

struct Running {
    child: Arc<Mutex<Child>>,
    stderr: std::thread::JoinHandle<Vec<u8>>,
}

impl Engine {
    pub fn new(exe: impl Into<PathBuf>) -> Self {
        Engine { exe: exe.into() }
    }

    pub fn exe(&self) -> &Path {
        &self.exe
    }

    fn command(&self, args: &[OsString]) -> Command {
        let mut c = Command::new(&self.exe);
        c.args(args);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
            c.creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS);
        }
        c
    }

    fn start(&self, args: &[OsString], stdin: Stdio, cancel: &Cancel) -> Result<(Running, ChildStdout)> {
        cancel.check()?;
        let mut child = self
            .command(args)
            .stdin(stdin)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { Error::NoEngine } else { e.into() })?;
        let out = child.stdout.take().unwrap();
        let mut err = child.stderr.take().unwrap();
        let stderr = std::thread::spawn(move || {
            let mut v = Vec::new();
            let _ = err.read_to_end(&mut v);
            v
        });
        let child = Arc::new(Mutex::new(child));
        cancel.add(&child);
        Ok((Running { child, stderr }, out))
    }

    /// Waits without holding the lock, so `Cancel::cancel` can always get in.
    fn wait(child: &Arc<Mutex<Child>>) -> Result<i32> {
        loop {
            if let Some(s) = child.lock().unwrap().try_wait()? {
                return Ok(s.code().unwrap_or(-1));
            }
            std::thread::sleep(std::time::Duration::from_millis(8));
        }
    }

    fn finish(r: Running, stdout: Vec<u8>, had_pw: bool, cancel: &Cancel) -> Result<Output> {
        let code = Self::wait(&r.child)?;
        let err = r.stderr.join().unwrap_or_default();
        cancel.remove(&r.child);
        cancel.check()?;
        let err = String::from_utf8_lossy(&err).into_owned();
        match code {
            0 => Ok(Output { stdout, warnings: vec![] }),
            1 => Ok(Output { stdout, warnings: warnings(&err) }),
            _ => Err(classify(&err, &String::from_utf8_lossy(&tail(&stdout)), had_pw)),
        }
    }

    /// Runs one command. The password goes through stdin, never on the command
    /// line, where any other program could read it.
    pub fn run(&self, args: &[OsString], pw: Option<&str>, progress: Progress, cancel: &Cancel) -> Result<Output> {
        let stdin = if pw.is_some() { Stdio::piped() } else { Stdio::null() };
        let (r, mut out) = self.start(args, stdin, cancel)?;
        if let Some(pw) = pw {
            send_password(&r.child, pw);
        }
        let stdout = read_progress(&mut out, progress);
        Self::finish(r, stdout, pw.is_some(), cancel)
    }

    /// Runs one command and returns at most `max` bytes of what it prints
    /// (used to preview a file without extracting it to disk).
    pub fn read(&self, args: &[OsString], pw: Option<&str>, max: usize, cancel: &Cancel) -> Result<(Vec<u8>, bool)> {
        let stdin = if pw.is_some() { Stdio::piped() } else { Stdio::null() };
        let (r, out) = self.start(args, stdin, cancel)?;
        if let Some(pw) = pw {
            send_password(&r.child, pw);
        }
        let mut data = Vec::new();
        let mut lim = out.take(max as u64 + 1);
        lim.read_to_end(&mut data)?;
        if data.len() > max {
            data.truncate(max);
            let _ = r.child.lock().unwrap().kill();
            let _ = Self::wait(&r.child);
            cancel.remove(&r.child);
            return Ok((data, true));
        }
        let o = Self::finish(r, data, pw.is_some(), cancel)?;
        Ok((o.stdout, false))
    }

    /// `first | second`: a compressed TAR is a TAR inside another archive.
    pub fn pipe(&self, first: &[OsString], second: &[OsString], progress: Progress, cancel: &Cancel) -> Result<Output> {
        cancel.check()?;
        let (a, a_out) = self.start(first, Stdio::null(), cancel)?;
        let started = self.start(second, Stdio::from(a_out), cancel);
        let (b, mut b_out) = match started {
            Ok(x) => x,
            Err(e) => {
                let _ = a.child.lock().unwrap().kill();
                let _ = Self::wait(&a.child);
                cancel.remove(&a.child);
                return Err(e);
            }
        };
        let stdout = read_progress(&mut b_out, progress);
        let rb = Self::finish(b, stdout, false, cancel);
        let ra = Self::finish(a, vec![], false, cancel);
        match (ra, rb) {
            (Err(Error::Cancelled), _) | (_, Err(Error::Cancelled)) => Err(Error::Cancelled),
            // The outer archive's error explains more than "bad TAR".
            (Err(e @ (Error::Damaged | Error::NotArchive | Error::MissingVolume)), _) => Err(e),
            (_, Err(e)) => Err(e),
            (Err(e), Ok(_)) => Err(e),
            (Ok(mut x), Ok(mut y)) => {
                y.warnings.append(&mut x.warnings);
                Ok(y)
            }
        }
    }
}

/// 7-Zip asks once to open and twice to encrypt; extra lines are ignored.
fn send_password(child: &Arc<Mutex<Child>>, pw: &str) {
    let stdin = child.lock().unwrap().stdin.take();
    if let Some(mut s) = stdin {
        let _ = s.write_all(format!("{pw}\n{pw}\n{pw}\n").as_bytes());
    }
}

fn tail(b: &[u8]) -> Vec<u8> {
    b[b.len().saturating_sub(16_384)..].to_vec()
}

/// Reads everything, and picks up "42% 7 - name" as it goes by.
fn read_progress(out: &mut impl Read, progress: Progress) -> Vec<u8> {
    let mut all = Vec::new();
    let mut line: Vec<u8> = Vec::new();
    let mut buf = [0u8; 32 * 1024];
    let mut last: Option<(u8, String)> = None;
    while let Ok(n) = out.read(&mut buf) {
        if n == 0 {
            break;
        }
        all.extend_from_slice(&buf[..n]);
        for &b in &buf[..n] {
            // Progress is redrawn in place with backspaces.
            if matches!(b, 8 | b'\r' | b'\n') {
                if let Some(p) = parse_progress(&line) {
                    if last.as_ref() != Some(&p) {
                        progress(Some(p.0), &p.1);
                        last = Some(p);
                    }
                }
                line.clear();
            } else if line.len() < 4096 {
                line.push(b);
            }
        }
    }
    all
}

fn parse_progress(line: &[u8]) -> Option<(u8, String)> {
    let s = std::str::from_utf8(line).ok()?.trim();
    let (pct, rest) = s.split_once('%')?;
    if pct.is_empty() || pct.len() > 3 {
        return None;
    }
    let pct: u8 = pct.trim().parse().ok().filter(|p| *p <= 100)?;
    // "7 - name", "7 + name", "+ name", "U name", or nothing yet.
    let rest = rest.trim();
    let rest = rest.trim_start_matches(|c: char| c.is_ascii_digit()).trim_start();
    let mut ch = rest.chars();
    let name = match (ch.next(), ch.next()) {
        (Some('-' | '+' | 'U' | 'T' | 'D' | 'R' | '=' | '.'), Some(' ')) => ch.as_str().trim(),
        _ => "",
    };
    Some((pct, name.to_string()))
}

fn warnings(err: &str) -> Vec<String> {
    err.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .filter(|l| !l.starts_with("Scan WARNINGS") && !l.starts_with("WARNINGS for") && !l.starts_with("-----") && !l.starts_with("Enter password"))
        .take(50)
        .map(str::to_string)
        .collect()
}

pub(crate) fn classify(err: &str, out: &str, had_pw: bool) -> Error {
    let has = |s: &str| err.contains(s) || out.contains(s);
    if has("Wrong password") || has("Cannot open encrypted archive") || has("Can not open encrypted archive") {
        return if had_pw { Error::WrongPassword } else { Error::NeedPassword };
    }
    if !had_pw && (has("Enter password") || has("Break signaled")) {
        return Error::NeedPassword;
    }
    if has("Missing volume") {
        return Error::MissingVolume;
    }
    if has("not enough space") || has("No space left") {
        return Error::DiskFull;
    }
    if has("Duplicate filename") {
        return Error::Duplicate;
    }
    if has("used by another process") {
        return Error::Busy;
    }
    if has("Access is denied") || has("Permission denied") {
        return Error::Denied;
    }
    if has("Unsupported Method") || has("Unsupported method") || has("Unsupported Windows") {
        return Error::Unsupported;
    }
    if has("Can't open as archive") || has("Cannot open the file as") || has("Can not open the file as") || has("Is not archive") {
        return Error::NotArchive;
    }
    if has("CRC Failed") || has("Data Error") || has("Headers Error") || has("Unexpected end") || has("Unavailable data") || has("There are some data after") || has("Unconfirmed start") {
        return Error::Damaged;
    }
    if has("Not implemented") || has("E_NOTIMPL") {
        return Error::Unsupported;
    }
    let msg = err.lines().map(str::trim).filter(|l| !l.is_empty()).next_back().unwrap_or("").to_string();
    Error::Failed(msg.chars().take(300).collect())
}

/// Shorthand for building argument lists from mixed string types.
#[macro_export]
macro_rules! args {
    ($($x:expr),* $(,)?) => { vec![$(std::ffi::OsString::from($x)),*] };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_lines() {
        assert_eq!(parse_progress(b" 12% 3 - a/b c.txt"), Some((12, "a/b c.txt".into())));
        assert_eq!(parse_progress(b"  0%"), Some((0, String::new())));
        assert_eq!(parse_progress(b" 77% + big.iso"), Some((77, "big.iso".into())));
        assert_eq!(parse_progress(b"0M Scan"), None);
        assert_eq!(parse_progress(b"Path = 100% done"), None);
    }

    #[test]
    fn errors() {
        assert_eq!(classify("ERROR: Wrong password : x", "", true), Error::WrongPassword);
        assert_eq!(classify("", "Enter password:", false), Error::NeedPassword);
        assert_eq!(classify("ERROR: Missing volume : a.002\nHeaders Error", "", false), Error::MissingVolume);
        assert_eq!(classify("ERROR: CRC Failed : x", "", false), Error::Damaged);
    }
}
