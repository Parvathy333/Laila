#![allow(non_snake_case)]

use std::ffi::c_void;
use std::fs;
use std::path::PathBuf;
use std::ptr;

// Windows Data Protection API (DPAPI) via crypt32.dll.
// Encrypts secrets bound to the current Windows user account.
// No plaintext API key is ever written to disk.

#[repr(C)]
struct DATA_BLOB {
    cbData: u32,
    pbData: *mut u8,
}

const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

#[link(name = "crypt32")]
extern "system" {
    fn CryptProtectData(
        pDataIn: *mut DATA_BLOB,
        szDataDescr: *const u16,
        pOptionalEntropy: *mut DATA_BLOB,
        pvReserved: *mut c_void,
        pPromptStruct: *mut c_void,
        dwFlags: u32,
        pDataOut: *mut DATA_BLOB,
    ) -> i32;
    fn CryptUnprotectData(
        pDataIn: *mut DATA_BLOB,
        ppszDataDescr: *mut *mut u16,
        pOptionalEntropy: *mut DATA_BLOB,
        pvReserved: *mut c_void,
        pPromptStruct: *mut c_void,
        dwFlags: u32,
        pDataOut: *mut DATA_BLOB,
    ) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn LocalFree(hMem: *mut c_void) -> *mut c_void;
}

fn secret_path(provider: &str) -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(
        PathBuf::from(appdata)
            .join("Laila")
            .join(format!("{}.dpapi", provider)),
    )
}

pub fn has_key(provider: &str) -> bool {
    secret_path(provider).map(|p| p.exists()).unwrap_or(false)
}

pub fn save_key(provider: &str, key: &str) -> Result<(), &'static str> {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return Err("API key is empty");
    }
    let path = secret_path(provider).ok_or("APPDATA not available")?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|_| "failed to create config dir")?;
    }

    let mut bytes = trimmed.as_bytes().to_vec();
    let mut in_blob = DATA_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_mut_ptr(),
    };
    let mut out_blob = DATA_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };

    let ok = unsafe {
        CryptProtectData(
            &mut in_blob,
            ptr::null(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    // Zero plaintext copy promptly.
    bytes.fill(0);

    if ok == 0 || out_blob.pbData.is_null() {
        return Err("DPAPI encryption failed");
    }

    let cipher =
        unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize).to_vec() };
    unsafe {
        LocalFree(out_blob.pbData as *mut c_void);
    }

    let tmp = path.with_extension("dpapi.tmp");
    fs::write(&tmp, cipher)
        .and_then(|_| fs::rename(&tmp, path))
        .map_err(|_| "failed to save encrypted key")
}

pub fn load_key(provider: &str) -> Option<String> {
    let path = secret_path(provider)?;
    let mut cipher = fs::read(path).ok()?;
    if cipher.is_empty() {
        return None;
    }
    let mut in_blob = DATA_BLOB {
        cbData: cipher.len() as u32,
        pbData: cipher.as_mut_ptr(),
    };
    let mut out_blob = DATA_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };

    let ok = unsafe {
        CryptUnprotectData(
            &mut in_blob,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if ok == 0 || out_blob.pbData.is_null() {
        return None;
    }
    let plain = unsafe {
        let s = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let res = String::from_utf8(s.to_vec()).ok();
        LocalFree(out_blob.pbData as *mut c_void);
        res
    };
    plain
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn delete_key(provider: &str) {
    if let Some(p) = secret_path(provider) {
        let _ = fs::remove_file(p);
    }
}
