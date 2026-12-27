//! Keys the user has written in. They are encrypted by Windows, so that only this user on this computer can read them, and
//! they are never shown again.
use crate::util::data_dir;
use std::path::PathBuf;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::*;

fn file(name: &str) -> PathBuf {
    data_dir().join(format!("{name}.key"))
}
fn turn(b: &[u8], lock: bool) -> Option<Vec<u8>> {
    let from = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as _ };
    let mut to = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if lock {
            CryptProtectData(&from, PCWSTR::null(), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to).ok()?
        } else {
            CryptUnprotectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to).ok()?
        }
        let out = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(to.pbData as _)));
        Some(out)
    }
}
pub fn put(name: &str, key: &str) -> bool {
    turn(key.as_bytes(), true).is_some_and(|b| styled_core::store::write_atomic(&file(name), &b).is_ok())
}
pub fn get(name: &str) -> Option<String> {
    String::from_utf8(turn(&std::fs::read(file(name)).ok()?, false)?).ok().filter(|k| !k.is_empty())
}
pub fn has(name: &str) -> bool {
    file(name).is_file()
}
pub fn forget(name: &str) {
    let _ = std::fs::remove_file(file(name));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_can_be_read_again_but_not_by_looking() {
        let b = turn(b"practice words", true).unwrap();
        assert!(!b.windows(8).any(|w| w == b"practice"));
        assert_eq!(turn(&b, false).unwrap(), b"practice words");
        assert!(turn(b"something else", false).is_none());
    }
}
