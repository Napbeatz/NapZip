//! Saved passwords. Windows encrypts them for this user account (DPAPI): the
//! file is useless on another computer or for another user.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone)]
struct Item {
    id: u64,
    label: String,
    password: String,
}

/// What the interface may see: never the password itself.
#[derive(Serialize)]
pub struct Shown {
    id: u64,
    label: String,
}

pub struct Vault {
    file: PathBuf,
    items: Mutex<Vec<Item>>,
    /// The file is there but could not be read: it is put aside, not written over.
    bad: AtomicBool,
    /// Something to tell the user, once: `restored` or `lost`.
    trouble: Mutex<Option<&'static str>>,
}

fn load(file: &Path) -> Option<Vec<Item>> {
    std::fs::read(file).ok().and_then(|b| dpapi::unprotect(&b)).and_then(|b| serde_json::from_slice(&b).ok())
}

impl Vault {
    pub fn open(file: PathBuf) -> Self {
        let there = file.exists();
        let backup = file.with_extension("bak.bin");
        let (items, bad, trouble) = match load(&file) {
            Some(v) => (v, false, None),
            None => match load(&backup) {
                Some(v) => (v, there, Some("restored")),
                None => (vec![], there, there.then_some("lost")),
            },
        };
        Vault { file, items: Mutex::new(items), bad: AtomicBool::new(bad), trouble: Mutex::new(trouble) }
    }

    pub fn trouble(&self) -> Option<&'static str> {
        self.trouble.lock().unwrap().take()
    }

    fn save(&self, items: &[Item]) -> Result<(), String> {
        let bytes = serde_json::to_vec(items).map_err(|e| e.to_string())?;
        let enc = dpapi::protect(&bytes).ok_or("failed:vault")?;
        if let Some(d) = self.file.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        if self.bad.load(Ordering::SeqCst) {
            std::fs::rename(&self.file, self.file.with_extension("bad.bin")).map_err(|_| "failed:vault")?;
            self.bad.store(false, Ordering::SeqCst);
        }
        let put = |to: &Path| {
            let tmp = self.file.with_extension("tmp");
            std::fs::write(&tmp, &enc).and_then(|_| std::fs::rename(&tmp, to))
        };
        put(&self.file).map_err(|e| format!("failed:{e}"))?;
        // The same content, so a deleted password does not live on in the copy.
        let _ = put(&self.file.with_extension("bak.bin"));
        Ok(())
    }

    pub fn list(&self) -> Vec<Shown> {
        self.items.lock().unwrap().iter().map(|i| Shown { id: i.id, label: i.label.clone() }).collect()
    }

    pub fn passwords(&self) -> Vec<String> {
        // Newest first: it is the likeliest one.
        self.items.lock().unwrap().iter().rev().map(|i| i.password.clone()).collect()
    }

    pub fn add(&self, label: &str, password: &str) -> Result<(), String> {
        let mut items = self.items.lock().unwrap();
        if password.is_empty() || items.iter().any(|i| i.password == password) {
            return Ok(());
        }
        let mut next = items.clone();
        let id = next.iter().map(|i| i.id).max().unwrap_or(0) + 1;
        next.push(Item { id, label: label.chars().take(80).collect(), password: password.into() });
        self.save(&next)?;
        *items = next;
        Ok(())
    }

    pub fn remove(&self, id: u64) -> Result<(), String> {
        let mut items = self.items.lock().unwrap();
        let next: Vec<Item> = items.iter().filter(|i| i.id != id).cloned().collect();
        self.save(&next)?;
        *items = next;
        Ok(())
    }
}

#[cfg(windows)]
mod dpapi {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData};

    fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
        // SAFETY: Windows filled `out` with a buffer of `cbData` bytes that we must free.
        unsafe {
            let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            LocalFree(out.pbData as _);
            v
        }
    }

    pub fn protect(data: &[u8]) -> Option<Vec<u8>> {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        // SAFETY: `input` points to `data`, which outlives the call; the other pointers may be null.
        let ok = unsafe { CryptProtectData(&input, std::ptr::null(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out) };
        (ok != 0).then(|| take(out))
    }

    pub fn unprotect(data: &[u8]) -> Option<Vec<u8>> {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        // SAFETY: as above.
        let ok = unsafe { CryptUnprotectData(&input, std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out) };
        (ok != 0).then(|| take(out))
    }
}

/// Other systems are for development only: nothing is written there.
#[cfg(not(windows))]
mod dpapi {
    pub fn protect(_: &[u8]) -> Option<Vec<u8>> {
        None
    }
    pub fn unprotect(_: &[u8]) -> Option<Vec<u8>> {
        None
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn saved_passwords_are_encrypted_and_come_back() {
        let dir = std::env::temp_dir().join(format!("napzip-vault-{}", std::process::id()));
        let file = dir.join("v.bin");
        let v = Vault::open(file.clone());
        v.add("العمل", "Secret-سر-1").unwrap();
        v.add("again", "Secret-سر-1").unwrap();
        v.add("two", "p2").unwrap();
        let raw = std::fs::read(&file).unwrap();
        assert!(!String::from_utf8_lossy(&raw).contains("Secret"));
        let v = Vault::open(file.clone());
        assert_eq!(v.passwords(), ["p2", "Secret-سر-1"]);
        assert_eq!(v.trouble(), None);
        v.remove(1).unwrap();
        assert_eq!(v.list().len(), 1);
        // Damaged: the copy is used, and the damaged file is kept aside.
        std::fs::write(&file, b"broken").unwrap();
        let v = Vault::open(file.clone());
        assert_eq!((v.passwords(), v.trouble(), v.trouble()), (vec!["p2".to_string()], Some("restored"), None));
        v.add("three", "p3").unwrap();
        assert_eq!(std::fs::read(file.with_extension("bad.bin")).unwrap(), b"broken");
        assert_eq!(Vault::open(file.clone()).passwords(), ["p3", "p2"]);
        // Both damaged: said once, and still never written over.
        std::fs::write(&file, b"broken2").unwrap();
        std::fs::write(file.with_extension("bak.bin"), b"x").unwrap();
        let v = Vault::open(file.clone());
        assert_eq!((v.list().len(), v.trouble()), (0, Some("lost")));
        assert_eq!(std::fs::read(&file).unwrap(), b"broken2");
        v.add("four", "p4").unwrap();
        assert_eq!(std::fs::read(file.with_extension("bad.bin")).unwrap(), b"broken2");
        let _ = std::fs::remove_dir_all(dir);
    }
}
