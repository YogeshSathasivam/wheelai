//! API keys in the system's own safe: the Keychain on macOS, Credential Manager on Windows.
//! Never in the preferences file, never logged, never shown again in full.

/// The service name keys are saved under; the account is the AI's id.
const SERVICE: &str = "WheelAI";

/// Whether `key` could be an API key: printable, no spaces, a sane length.
pub fn valid(key: &str) -> bool {
    (8..=512).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_graphic())
}
/// The last four characters, the only part the AI page shows.
pub fn tail(key: &str) -> &str {
    &key[key.len().saturating_sub(4)..]
}

#[cfg(target_os = "macos")]
mod store {
    use super::SERVICE;
    use crate::Check;
    use security_framework::passwords::{
        delete_generic_password, get_generic_password, set_generic_password,
    };
    const NOT_FOUND: i32 = -25300;
    pub fn load(id: &str) -> Option<Vec<u8>> {
        get_generic_password(SERVICE, id).ok()
    }
    pub fn save(id: &str, key: &str) -> Check<()> {
        set_generic_password(SERVICE, id, key.as_bytes())
            .map_err(|_| "Couldn't save the key".into())
    }
    pub fn forget(id: &str) -> Check<()> {
        match delete_generic_password(SERVICE, id) {
            Err(e) if e.code() != NOT_FOUND => Err("Couldn't remove the key".into()),
            _ => Ok(()),
        }
    }
}

#[cfg(windows)]
mod store {
    use super::SERVICE;
    use crate::Check;
    use windows::Win32::Foundation::ERROR_NOT_FOUND;
    use windows::Win32::Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree,
        CredReadW, CredWriteW,
    };
    use windows::core::{PCWSTR, PWSTR};
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }
    fn target(id: &str) -> Vec<u16> {
        wide(&format!("{SERVICE}/{id}"))
    }
    pub fn load(id: &str) -> Option<Vec<u8>> {
        let t = target(id);
        let mut c: *mut CREDENTIALW = std::ptr::null_mut();
        // SAFETY: `t` is NUL-terminated and outlives the call; `c` receives a buffer we free.
        unsafe { CredReadW(PCWSTR(t.as_ptr()), CRED_TYPE_GENERIC, None, &mut c) }.ok()?;
        // SAFETY: on success `c` points to a credential whose blob has the stated size.
        let blob = unsafe {
            let cred = &*c;
            let b = if cred.CredentialBlob.is_null() {
                vec![]
            } else {
                std::slice::from_raw_parts(cred.CredentialBlob, cred.CredentialBlobSize as usize)
                    .to_vec()
            };
            CredFree(c as *const _);
            b
        };
        Some(blob)
    }
    pub fn save(id: &str, key: &str) -> Check<()> {
        let mut t = target(id);
        let mut user = wide(SERVICE);
        let mut blob = key.as_bytes().to_vec();
        let cred = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(t.as_mut_ptr()),
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            UserName: PWSTR(user.as_mut_ptr()),
            ..Default::default()
        };
        // SAFETY: every pointer in `cred` refers to a buffer that outlives the call.
        let saved = unsafe { CredWriteW(&cred, 0) };
        blob.fill(0);
        saved.map_err(|_| "Couldn't save the key".into())
    }
    pub fn forget(id: &str) -> Check<()> {
        let t = target(id);
        // SAFETY: `t` is NUL-terminated and outlives the call.
        match unsafe { CredDeleteW(PCWSTR(t.as_ptr()), CRED_TYPE_GENERIC, None) } {
            Err(e) if e.code() != ERROR_NOT_FOUND.to_hresult() => {
                Err("Couldn't remove the key".into())
            }
            _ => Ok(()),
        }
    }
}

/// The key saved for this AI, if any and if it still looks like one.
pub fn load(id: &str) -> Option<String> {
    String::from_utf8(store::load(id)?)
        .ok()
        .filter(|k| valid(k))
}
pub fn save(id: &str, key: &str) -> crate::Check<()> {
    if !valid(key) {
        return Err("That doesn't look like a key".into());
    }
    store::save(id, key)
}
/// The most Windows keeps in one place.
const LONG: usize = 2560;
/// Whether a sign-in, kept as one line of JSON, fits the safe.
fn fits(line: &str) -> bool {
    line.len() <= LONG && line.bytes().all(|b| b.is_ascii_graphic())
}
/// A saved sign-in, which is longer than a key.
pub fn load_sign_in(id: &str) -> Option<String> {
    String::from_utf8(store::load(id)?).ok().filter(|l| fits(l))
}
pub fn save_sign_in(id: &str, line: &str) -> crate::Check<()> {
    if !fits(line) {
        return Err("Couldn't save the sign-in".into());
    }
    store::save(id, line)
}
/// Deletes this AI's key and looks that it's gone; nothing to delete is fine.
pub fn forget(id: &str) -> crate::Check<()> {
    store::forget(id)?;
    match store::load(id) {
        Some(_) => Err("Couldn't remove the key".into()),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn key_shapes() {
        assert!(valid("sk-or-v1-0123456789abcdef"));
        for k in [
            "short",
            "has space inside",
            "line\nbreak12",
            "ключ-ключ-ключ",
        ] {
            assert!(!valid(k), "{k}");
        }
        assert_eq!(tail("sk-abcdef1234"), "1234");
        assert_eq!(tail("ab"), "ab");
    }
    /// Writes to the real safe under a throwaway name. macOS may ask for the login password.
    #[test]
    #[cfg_attr(target_os = "macos", ignore = "Touches the login Keychain")]
    fn round_trip() {
        let id = format!("test-{}", std::process::id());
        assert_eq!(load(&id), None);
        save(&id, "test-key-0123456789").unwrap();
        assert_eq!(load(&id).as_deref(), Some("test-key-0123456789"));
        save(&id, "test-key-replaced").unwrap();
        assert_eq!(load(&id).as_deref(), Some("test-key-replaced"));
        forget(&id).unwrap();
        assert_eq!(load(&id), None);
        forget(&id).unwrap();
        assert!(save(&id, "bad key").is_err());
    }
}
