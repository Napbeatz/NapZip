//! Saved passwords. Windows encrypts them for this user account (DPAPI): the
//! file is useless on another computer or for another user.

use std::path::PathBuf;
use std::sync::Mutex;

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
}

impl Vault {
    pub fn open(file: PathBuf) -> Self {
        let items = std::fs::read(&file).ok().and_then(|b| dpapi::unprotect(&b)).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Vault { file, items: Mutex::new(items) }
    }

    fn save(&self, items: &[Item]) -> Result<(), String> {
        let bytes = serde_json::to_vec(items).map_err(|e| e.to_string())?;
        let enc = dpapi::protect(&bytes).ok_or("failed:vault")?;
        if let Some(d) = self.file.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        let tmp = self.file.with_extension("tmp");
        std::fs::write(&tmp, enc).and_then(|_| std::fs::rename(&tmp, &self.file)).map_err(|e| format!("failed:{e}"))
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
        let v = Vault::open(file);
        assert_eq!(v.passwords(), ["p2", "Secret-سر-1"]);
        v.remove(1).unwrap();
        assert_eq!(v.list().len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }
}
