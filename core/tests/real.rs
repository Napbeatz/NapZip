//! Every operation on real archives, with the real engine.
//! `NAPZIP_7Z` points to 7z(.exe); otherwise 7zz / 7z from PATH is used.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use napzip_core::archive::{self, Conflict, ExtractOpts, Mode};
use napzip_core::create::{self, CreateOpts};
use napzip_core::engine::quiet;
use napzip_core::{Cancel, Engine, Error};

fn eng() -> Engine {
    Engine::new(std::env::var("NAPZIP_7Z").unwrap_or_else(|_| if cfg!(windows) { "7z.exe".into() } else { "7zz".into() }))
}
fn c() -> Cancel {
    Cancel::default()
}

struct Box_ {
    d: tempfile::TempDir,
}
impl Box_ {
    fn new() -> Self {
        let d = tempfile::Builder::new().prefix("ملفات تجربة ").tempdir().unwrap();
        let b = Box_ { d };
        b.write("مصدر/تقرير الحضور.txt", "السلام عليكم");
        b.write("مصدر/فرعي/جدول 1.csv", "a,b\n1,2\n");
        b.write("مصدر/فرعي/empty.txt", "");
        b.write("notes.txt", &"hello world ".repeat(20_000));
        b
    }
    fn p(&self, s: &str) -> PathBuf {
        s.split('/').fold(self.d.path().to_path_buf(), |a, x| a.join(x))
    }
    fn write(&self, s: &str, t: &str) {
        let p = self.p(s);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, t).unwrap();
    }
    fn make(&self, name: &str, format: &str, f: impl FnOnce(&mut CreateOpts)) -> PathBuf {
        let mut o = CreateOpts { sources: vec![self.p("مصدر"), self.p("notes.txt")], dest: self.p(name), format: format.into(), level: 5, verify: true, ..Default::default() };
        f(&mut o);
        create::create(&eng(), &o, &quiet, &c()).unwrap().file
    }
    fn left_over(&self) -> Vec<String> {
        fs::read_dir(self.d.path()).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with(".napzip")).collect()
    }
}
fn read(p: &Path) -> String {
    fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}
fn names(a: &Path, pw: Option<&str>) -> Vec<String> {
    let mut v: Vec<String> = archive::list(&eng(), a, pw, &c()).unwrap().entries.into_iter().filter(|e| !e.d).map(|e| e.p).collect();
    v.sort();
    v
}
fn ex(a: &Path, dest: PathBuf) -> ExtractOpts {
    ExtractOpts { archive: a.into(), dest, ..Default::default() }
}

#[test]
fn every_format_round_trips() {
    let b = Box_::new();
    for f in ["zip", "7z", "tar", "tar.gz"] {
        let a = b.make(&format!("كل الملفات.{f}"), f, |_| {});
        assert_eq!(names(&a, None), ["notes.txt", "مصدر/تقرير الحضور.txt", "مصدر/فرعي/empty.txt", "مصدر/فرعي/جدول 1.csv"], "{f}");
        let out = b.p(&format!("out-{f}"));
        let r = archive::extract(&eng(), &ex(&a, out.clone()), &quiet, &c()).unwrap();
        // More than one item at the top: a folder is made for them.
        assert_eq!(r.folder, out.join("كل الملفات"), "{f}");
        assert_eq!(r.files, 4);
        assert_eq!(read(&r.folder.join("مصدر").join("تقرير الحضور.txt")), "السلام عليكم");
        archive::test(&eng(), &a, &[], None, &quiet, &c()).unwrap();
    }
    assert!(b.left_over().is_empty());
}

#[test]
fn smart_folder_does_not_nest() {
    let b = Box_::new();
    let a = b.make("مصدر.zip", "zip", |o| o.sources.truncate(1));
    let out = b.p("out");
    for mode in [Mode::Smart, Mode::Folder] {
        let _ = fs::remove_dir_all(&out);
        let r = archive::extract(&eng(), &ExtractOpts { mode, ..ex(&a, out.clone()) }, &quiet, &c()).unwrap();
        assert_eq!(r.folder, out.join("مصدر"), "{mode:?}");
        assert!(out.join("مصدر").join("فرعي").is_dir());
        // Again: the first copy is not touched.
        let r = archive::extract(&eng(), &ExtractOpts { mode, ..ex(&a, out.clone()) }, &quiet, &c()).unwrap();
        assert!(r.folder.starts_with(out.join("مصدر (2)")), "{:?}", r.folder);
    }
}

#[test]
fn passwords() {
    let b = Box_::new();
    let o = CreateOpts { sources: vec![b.p("notes.txt")], dest: b.p("ar.zip"), format: "zip".into(), password: Some("سر".into()), ..Default::default() };
    assert_eq!(create::create(&eng(), &o, &quiet, &c()).unwrap_err(), Error::PasswordChars);
    for (f, hide, pw) in [("zip", false, "s3cret \"pass\" !"), ("7z", false, "سر قوي!123"), ("7z", true, "سر قوي!123")] {
        let a = b.make(&format!("enc-{hide}.{f}"), f, |o| {
            o.password = Some(pw.into());
            o.hide_names = hide;
        });
        let l = archive::list(&eng(), &a, None, &c());
        if hide {
            assert_eq!(l.unwrap_err(), Error::NeedPassword);
            assert_eq!(archive::list(&eng(), &a, Some("خطأ"), &c()).unwrap_err(), Error::WrongPassword);
        } else {
            assert!(l.unwrap().encrypted);
        }
        let out = b.p(&format!("out-{f}-{hide}"));
        let o = ex(&a, out.clone());
        assert_eq!(archive::extract(&eng(), &o, &quiet, &c()).unwrap_err(), Error::NeedPassword);
        assert_eq!(archive::extract(&eng(), &ExtractOpts { password: Some("خطأ".into()), ..o.clone() }, &quiet, &c()).unwrap_err(), Error::WrongPassword);
        assert!(fs::read_dir(&out).map(|r| r.count()).unwrap_or(0) == 0, "nothing is written for a wrong password");
        assert!(!archive::check_password(&eng(), &a, None, "x", &c()).unwrap());
        assert!(archive::check_password(&eng(), &a, None, pw, &c()).unwrap());
        let r = archive::extract(&eng(), &ExtractOpts { password: Some(pw.into()), ..o }, &quiet, &c()).unwrap();
        assert_eq!(read(&r.folder.join("مصدر").join("تقرير الحضور.txt")), "السلام عليكم");

        // Editing keeps the same password.
        b.write("new.txt", "جديد");
        archive::add(&eng(), &a, "مصدر/فرعي", &[b.p("new.txt")], Some(pw), &quiet, &c()).unwrap();
        archive::rename(&eng(), &a, "notes.txt", "ملاحظات.txt", Some(pw), &c()).unwrap();
        archive::delete(&eng(), &a, &["مصدر/تقرير الحضور.txt".into()], Some(pw), &quiet, &c()).unwrap();
        assert_eq!(names(&a, Some(pw)), ["ملاحظات.txt", "مصدر/فرعي/empty.txt", "مصدر/فرعي/new.txt", "مصدر/فرعي/جدول 1.csv"].into_iter().map(String::from).collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>());
        let l = archive::list(&eng(), &a, Some(pw), &c()).unwrap();
        assert!(l.entries.iter().filter(|e| !e.d && e.s > 0).all(|e| e.e), "every file stays protected");
        assert_eq!(l.names_encrypted, hide);
        assert_eq!(archive::add(&eng(), &a, "", &[b.p("new.txt")], Some("خطأ"), &quiet, &c()).unwrap_err(), Error::WrongPassword);
    }
}

#[test]
fn split_and_join() {
    let b = Box_::new();
    let noise: String = (0..60_000u32).map(|i| char::from(33 + ((i.wrapping_mul(2654435761) >> 13) % 90) as u8)).collect();
    b.write("noise.txt", &noise);
    let r = create::create(
        &eng(),
        &CreateOpts { sources: vec![b.p("noise.txt")], dest: b.p("كبير.zip"), format: "zip".into(), level: 0, volume: 20_000, verify: true, ..Default::default() },
        &quiet,
        &c(),
    )
    .unwrap();
    assert!(r.parts >= 3, "{r:?}");
    assert_eq!(r.file, b.p("كبير.zip.001"));
    assert!(fs::metadata(&r.file).unwrap().len() <= 20_000);
    let l = archive::list(&eng(), &r.file, None, &c()).unwrap();
    assert!(!l.editable && l.kind == "zip" && l.volumes >= 3, "{l:?}");
    let x = archive::extract(&eng(), &ex(&r.file, b.p("out")), &quiet, &c()).unwrap();
    assert_eq!(x.select.as_deref(), Some(b.p("out/noise.txt").as_path()));
    assert_eq!(read(&b.p("out/noise.txt")), noise);
    // A missing part is reported, not silently cut short.
    fs::remove_file(b.p("كبير.zip.002")).unwrap();
    let e = archive::extract(&eng(), &ex(&r.file, b.p("out2")), &quiet, &c()).unwrap_err();
    assert!(matches!(e, Error::MissingVolume | Error::Damaged | Error::NotArchive), "{e:?}");
    // Small enough for one part: a plain name.
    assert_eq!(b.make("small.zip", "zip", |o| o.volume = 10 << 20), b.p("small.zip"));
}

#[test]
fn chosen_files_and_conflicts() {
    let b = Box_::new();
    for f in ["zip", "tar.gz"] {
        let a = b.make(&format!("a.{f}"), f, |_| {});
        let out = b.p(&format!("pick-{f}"));
        let o = ExtractOpts { items: vec!["مصدر/فرعي/جدول 1.csv".into(), "مصدر/فرعي/empty.txt".into()], base: "مصدر/فرعي".into(), ..ex(&a, out.clone()) };
        archive::extract(&eng(), &o, &quiet, &c()).unwrap();
        assert_eq!(read(&out.join("جدول 1.csv")), "a,b\n1,2\n");
        fs::write(out.join("جدول 1.csv"), "قديم").unwrap();
        archive::extract(&eng(), &ExtractOpts { conflict: Conflict::Skip, ..o.clone() }, &quiet, &c()).unwrap();
        assert_eq!(read(&out.join("جدول 1.csv")), "قديم");
        archive::extract(&eng(), &o, &quiet, &c()).unwrap();
        assert_eq!(read(&out.join("جدول 1 (2).csv")), "a,b\n1,2\n");
        archive::extract(&eng(), &ExtractOpts { conflict: Conflict::Overwrite, ..o.clone() }, &quiet, &c()).unwrap();
        assert_eq!(read(&out.join("جدول 1.csv")), "a,b\n1,2\n");
        // a whole folder
        archive::extract(&eng(), &ExtractOpts { items: vec!["مصدر".into()], base: String::new(), ..o }, &quiet, &c()).unwrap();
        assert!(out.join("مصدر").join("فرعي").join("empty.txt").is_file());
        assert!(fs::read_dir(&out).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().starts_with(".napzip")));

        let (d, cut) = archive::read(&eng(), &a, "مصدر/تقرير الحضور.txt", None, 1000, &c()).unwrap();
        assert_eq!((String::from_utf8(d).unwrap().as_str(), cut), ("السلام عليكم", false));
        let (d, cut) = archive::read(&eng(), &a, "notes.txt", None, 100, &c()).unwrap();
        assert_eq!((d.len(), cut), (100, true));
    }
}

#[test]
fn editing() {
    let b = Box_::new();
    b.write("new/a [1].txt", "1");
    b.write("notes2/notes.txt", "نسخة جديدة");
    for f in ["zip", "7z", "tar"] {
        let a = b.make(&format!("e.{f}"), f, |_| {});
        archive::add(&eng(), &a, "", &[b.p("new"), b.p("notes2/notes.txt")], None, &quiet, &c()).unwrap();
        archive::add(&eng(), &a, "مصدر", &[b.p("new"), b.p("notes2/notes.txt")], None, &quiet, &c()).unwrap();
        archive::add(&eng(), &a, "مصدر", &[b.p("notes2/notes.txt")], None, &quiet, &c()).unwrap();
        let n = names(&a, None);
        for x in ["new/a [1].txt", "مصدر/new/a [1].txt", "مصدر/notes.txt"] {
            assert_eq!(n.iter().filter(|y| *y == x).count(), 1, "{f}: {x} in {n:?}");
        }
        let (d, _) = archive::read(&eng(), &a, "notes.txt", None, 1000, &c()).unwrap();
        assert_eq!(String::from_utf8(d).unwrap(), "نسخة جديدة");
        assert_eq!(archive::rename(&eng(), &a, "مصدر", "المصدر", None, &c()).unwrap(), "المصدر");
        assert_eq!(archive::rename(&eng(), &a, "المصدر", "NEW", None, &c()).unwrap_err(), Error::Exists);
        archive::delete(&eng(), &a, &["المصدر/فرعي".into(), "new".into()], None, &quiet, &c()).unwrap();
        assert!(!names(&a, None).iter().any(|x| x.contains("فرعي") || x.starts_with("new/")), "{f}");
        assert_eq!(archive::add(&eng(), &a, "", std::slice::from_ref(&a), None, &quiet, &c()).unwrap_err(), Error::Duplicate);
        archive::test(&eng(), &a, &[], None, &quiet, &c()).unwrap();
    }
    let t = b.make("ro.tar.gz", "tar.gz", |_| {});
    assert_eq!(archive::delete(&eng(), &t, &["notes.txt".into()], None, &quiet, &c()).unwrap_err(), Error::ReadOnly);
    assert!(b.left_over().is_empty());
}

#[test]
fn convert_and_overwrite() {
    let b = Box_::new();
    let a = b.make("x.7z", "7z", |o| o.password = Some("p1".into()));
    let to = CreateOpts { dest: b.p("x.zip"), format: "zip".into(), level: 5, ..Default::default() };
    assert_eq!(create::convert(&eng(), &a, None, &to, &quiet, &c()).unwrap_err(), Error::NeedPassword);
    create::convert(&eng(), &a, Some("p1".into()), &to, &quiet, &c()).unwrap();
    assert_eq!(names(&b.p("x.zip"), None).len(), 4);
    assert_eq!(create::convert(&eng(), &a, Some("p1".into()), &to, &quiet, &c()).unwrap_err(), Error::Exists);
    create::convert(&eng(), &a, Some("p1".into()), &CreateOpts { overwrite: true, format: "zip".into(), ..to }, &quiet, &c()).unwrap();
    assert!(a.exists());
    assert!(b.left_over().is_empty());
}

#[test]
fn bad_input() {
    let b = Box_::new();
    assert_eq!(archive::list(&eng(), &b.p("notes.txt"), None, &c()).unwrap_err(), Error::NotArchive);
    assert_eq!(archive::list(&eng(), &b.p("nope.zip"), None, &c()).unwrap_err(), Error::NotFound);
    let a = b.make("d.7z", "7z", |_| {});
    let mut d = fs::read(&a).unwrap();
    for x in &mut d[40..90] {
        *x ^= 0x5a;
    }
    fs::write(&a, d).unwrap();
    assert_eq!(archive::test(&eng(), &a, &[], None, &quiet, &c()).unwrap_err(), Error::Damaged);
    assert_eq!(archive::list(&Engine::new("no-such-7z"), &a, None, &c()).unwrap_err(), Error::NoEngine);
    // The archive is made inside the folder being compressed.
    let r = create::create(&eng(), &CreateOpts { sources: vec![b.p("مصدر")], dest: b.p("مصدر/self.zip"), format: "zip".into(), level: 1, ..Default::default() }, &quiet, &c()).unwrap();
    assert!(!names(&r.file, None).iter().any(|n| n.contains("napzip") || n.contains("self")));
}

#[test]
fn progress_and_cancel() {
    let b = Box_::new();
    let mut x = 88172645463325252u64;
    let data: Vec<u8> = (0..60_000_000 / 8)
        .flat_map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x.to_le_bytes()
        })
        .collect();
    fs::write(b.p("big.bin"), &data).unwrap();
    let seen = Mutex::new(Vec::new());
    let cancel = c();
    let stop = cancel.clone();
    let o = CreateOpts { sources: vec![b.p("big.bin")], dest: b.p("big.7z"), format: "7z".into(), level: 9, ..Default::default() };
    let r = create::create(
        &eng(),
        &o,
        &|p, f: &str| {
            seen.lock().unwrap().push((p, f.to_string()));
            if p.unwrap_or(0) >= 5 {
                stop.cancel();
            }
        },
        &cancel,
    );
    assert_eq!(r.unwrap_err(), Error::Cancelled);
    assert!(seen.lock().unwrap().iter().any(|(_, f)| f.contains("big.bin")));
    assert!(!b.p("big.7z").exists());
    assert!(b.left_over().is_empty(), "{:?}", b.left_over());
}

/// Old ZIP files with Arabic names in Windows and DOS encodings. Only the
/// Windows engine converts code pages, so the names are checked there.
#[test]
fn arabic_names_in_old_zip_files() {
    let b = Box_::new();
    let name = "تقرير.txt";
    let win = encoding(name, 1256);
    let dos = encoding(name, 720);
    for (raw, cp) in [(win, 1256), (dos, 720), (name.as_bytes().to_vec(), 65001)] {
        let a = b.p(&format!("cp{cp}.zip"));
        fs::write(&a, stored_zip(&raw, b"ok")).unwrap();
        let l = archive::list(&eng(), &a, None, &c()).unwrap();
        assert_eq!(l.codepage, Some(cp));
        if cfg!(windows) || cp == 65001 {
            assert_eq!(l.entries[0].p, name, "cp{cp}");
            archive::extract(&eng(), &ex(&a, b.p(&format!("o{cp}"))), &quiet, &c()).unwrap();
            assert_eq!(read(&b.p(&format!("o{cp}/{name}"))), "ok");
            assert_eq!(archive::read(&eng(), &a, name, None, 10, &c()).unwrap().0, b"ok");
        }
    }
}

fn encoding(s: &str, cp: u32) -> Vec<u8> {
    let table: &[(char, u8, u8)] = &[('ت', 0xCA, 0xA2), ('ق', 0xDE, 0xE7), ('ر', 0xD1, 0xA9), ('ي', 0xED, 0xEF)];
    s.chars().map(|ch| table.iter().find(|t| t.0 == ch).map(|t| if cp == 1256 { t.1 } else { t.2 }).unwrap_or(ch as u8)).collect()
}

fn stored_zip(name: &[u8], data: &[u8]) -> Vec<u8> {
    let crc = {
        let mut c = !0u32;
        for b in data {
            c ^= *b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
            }
        }
        !c
    };
    let mut mid = Vec::new();
    for v in [0u16, 0, 0x6000, 0x5a21] {
        mid.extend(v.to_le_bytes());
    }
    mid.extend(crc.to_le_bytes());
    mid.extend((data.len() as u32).to_le_bytes());
    mid.extend((data.len() as u32).to_le_bytes());
    mid.extend((name.len() as u16).to_le_bytes());
    mid.extend(0u16.to_le_bytes());
    let mut z = b"PK\x03\x04\x14\x00".to_vec();
    z.extend(&mid);
    z.extend(name);
    z.extend(data);
    let at = z.len() as u32;
    z.extend(b"PK\x01\x02\x14\x00\x14\x00");
    z.extend(&mid);
    z.extend([0u8; 14]);
    z.extend(name);
    let size = z.len() as u32 - at;
    z.extend(b"PK\x05\x06\0\0\0\0\x01\0\x01\0");
    z.extend(size.to_le_bytes());
    z.extend(at.to_le_bytes());
    z.extend([0, 0]);
    z
}

/// Cancelling must not leave half a folder, and must not touch what was there.
#[test]
fn cancel_leaves_nothing_behind() {
    let b = Box_::new();
    let mut x = 9u64;
    for i in 0..40 {
        let d: Vec<u8> = (0..250_000)
            .flat_map(|_| {
                x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
                x.to_le_bytes()
            })
            .collect();
        let p = b.p(&format!("مشروع/{i}.bin"));
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, d).unwrap();
    }
    let o = CreateOpts { sources: vec![b.p("مشروع")], dest: b.p("p.7z"), format: "7z".into(), level: 5, ..Default::default() };
    let a = create::create(&eng(), &o, &quiet, &c()).unwrap().file;
    b.write("out/mine.txt", "x");
    let cancel = c();
    let stop = cancel.clone();
    let r = archive::extract(&eng(), &ExtractOpts { archive: a.clone(), dest: b.p("out"), ..Default::default() }, &|p, _| if p.unwrap_or(0) >= 1 { stop.cancel() }, &cancel);
    assert_eq!(r.unwrap_err(), Error::Cancelled);
    assert_eq!(fs::read_dir(b.p("out")).unwrap().count(), 1, "only the file that was there");
    // Damaged: what came out stays, and the error says where.
    let mut d = fs::read(&a).unwrap();
    let n = d.len() / 2;
    for x in &mut d[n..n + 500] {
        *x ^= 0x55;
    }
    fs::write(b.p("bad.7z"), d).unwrap();
    let r = archive::extract(&eng(), &ExtractOpts { archive: b.p("bad.7z"), dest: b.p("out"), ..Default::default() }, &quiet, &c());
    assert_eq!(r.unwrap_err(), Error::Partial(b.p("out/مشروع")));
    assert!(b.left_over().is_empty());
}

#[test]
fn undo_an_edit() {
    let b = Box_::new();
    for f in ["zip", "7z", "tar"] {
        let a = b.make(&format!("u.{f}"), f, |_| {});
        let before = names(&a, None);
        let mut u = archive::Undo::before(&a).unwrap();
        archive::delete(&eng(), &a, &["مصدر".into()], None, &quiet, &c()).unwrap();
        u.done();
        assert_ne!(names(&a, None), before, "{f}");
        u.restore().unwrap();
        assert_eq!(names(&a, None), before, "{f}");
        // Changed by someone else since: the undo steps aside.
        let mut u = archive::Undo::before(&a).unwrap();
        archive::rename(&eng(), &a, "notes.txt", "n.txt", None, &c()).unwrap();
        u.done();
        archive::delete(&eng(), &a, &["n.txt".into()], None, &quiet, &c()).unwrap();
        assert!(u.restore().is_err());
        assert!(!names(&a, None).iter().any(|n| n == "n.txt" || n == "notes.txt"), "{f}");
    }
    assert!(b.left_over().is_empty());
}

#[test]
fn replacing_keeps_the_old_one_until_the_new_is_ready() {
    let b = Box_::new();
    let a = b.make("r.zip", "zip", |_| {});
    let old = fs::read(&a).unwrap();
    let o = CreateOpts { sources: vec![b.p("notes.txt")], dest: a.clone(), format: "zip".into(), level: 5, overwrite: true, ..Default::default() };
    let r = create::create_with(&eng(), &o, &quiet, &c(), &|p| {
        assert_eq!(fs::read(&p[0]).unwrap(), old);
        fs::rename(&p[0], b.p("bin.zip")).is_ok()
    });
    assert!(r.unwrap().binned);
    assert_eq!(names(&a, None), ["notes.txt"]);
    assert_eq!(fs::read(b.p("bin.zip")).unwrap(), old);
    // No Recycle Bin (a network drive): replaced all the same.
    assert!(!create::create(&eng(), &o, &quiet, &c()).unwrap().binned);
    assert!(b.left_over().is_empty());
}
