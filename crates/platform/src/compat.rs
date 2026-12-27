//! What the pages "Compatibility", "Security" and "Digital Signatures" of Windows are about.
use crate::util::{reg_delete, reg_set_text, reg_text, text};
use std::ffi::c_void;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Security::Cryptography::*;
use windows::Win32::Security::WinTrust::*;
use windows::Win32::Security::*;
use windows::Win32::System::Registry::*;

const LAYERS: &str = r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers";
/// The Windows a program can be made to believe in, newest first.
pub const MODES: [(&str, &str); 6] = [("WIN8RTM", "Windows 8"), ("WIN7RTM", "Windows 7"), ("VISTASP2", "Windows Vista"), ("WINXPSP3", "Windows XP"), ("WIN98", "Windows 98"), ("WIN95", "Windows 95")];
const OTHER_MODES: [&str; 3] = ["VISTASP1", "VISTARTM", "WINXPSP2"];

/// How Windows is to run a program.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Compat {
    pub admin: bool,
    /// The Windows it is to believe in, as Windows writes it; empty for this one.
    pub mode: String,
    /// 0, 8 or 16 bits.
    pub colours: u8,
    pub small: bool,
    /// Without what Windows does to full screen on its own.
    pub plain_full: bool,
    pub restart: bool,
    /// Who enlarges it on fine screens: 0 as usual, 1 the program, 2 Windows, 3 Windows, sharper.
    pub scale: u8,
    /// What else is written there stays there.
    pub rest: Vec<String>,
}
impl Compat {
    fn read(s: &str) -> Compat {
        let mut c = Compat::default();
        for t in s.split_whitespace().filter(|t| *t != "~") {
            match t {
                "RUNASADMIN" => c.admin = true,
                "256COLOR" => c.colours = 8,
                "16BITCOLOR" => c.colours = 16,
                "640X480" => c.small = true,
                "DISABLEDXMAXIMIZEDWINDOWEDMODE" => c.plain_full = true,
                "REGISTERAPPRESTART" => c.restart = true,
                "HIGHDPIAWARE" => c.scale = 1,
                "DPIUNAWARE" => c.scale = c.scale.max(2),
                "GDIDPISCALING" => c.scale = 3,
                m if MODES.iter().any(|x| x.0 == m) || OTHER_MODES.contains(&m) => c.mode = m.into(),
                o => c.rest.push(o.into()),
            }
        }
        c
    }
    fn write(&self) -> String {
        let all = [
            (self.admin, "RUNASADMIN"),
            (self.plain_full, "DISABLEDXMAXIMIZEDWINDOWEDMODE"),
            (self.restart, "REGISTERAPPRESTART"),
            (self.small, "640X480"),
            (self.colours == 8, "256COLOR"),
            (self.colours == 16, "16BITCOLOR"),
            (self.scale == 1, "HIGHDPIAWARE"),
            (self.scale == 3, "GDIDPISCALING"),
            (self.scale > 1, "DPIUNAWARE"),
            (!self.mode.is_empty(), self.mode.as_str()),
        ];
        let v: Vec<&str> = all.iter().filter(|a| a.0).map(|a| a.1).chain(self.rest.iter().map(|r| r.as_str())).collect();
        if v.is_empty() {
            String::new()
        } else {
            format!("~ {}", v.join(" "))
        }
    }
}
/// Whether Windows has such settings for this file.
pub fn fits(path: &str) -> bool {
    let p = path.to_lowercase();
    [".exe", ".bat", ".cmd", ".msi"].iter().any(|e| p.ends_with(e))
}
pub fn read(path: &str) -> Compat {
    Compat::read(&reg_text(HKEY_CURRENT_USER, LAYERS, path).unwrap_or_default())
}
/// Something is set for everybody, which only an administrator changes.
pub fn for_all(path: &str) -> bool {
    reg_text(HKEY_LOCAL_MACHINE, LAYERS, path).is_some_and(|t| !t.trim().is_empty())
}
pub fn write(path: &str, c: &Compat) -> Result<()> {
    let t = c.write();
    if t.is_empty() {
        reg_delete(HKEY_CURRENT_USER, LAYERS, path);
        return Ok(());
    }
    reg_set_text(HKEY_CURRENT_USER, LAYERS, path, &t)
}

/// What somebody may do with a file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Right {
    pub who: String,
    /// As bits, for `Right::level`.
    pub mask: u32,
    pub denied: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Level {
    Full,
    Change,
    ReadWrite,
    Run,
    Read,
    Write,
    Special,
}
impl Right {
    pub fn level(&self) -> Level {
        let all = [(0x1f_01ff, Level::Full), (0x13_01bf, Level::Change), (0x12_019f, Level::ReadWrite), (0x12_00a9, Level::Run), (0x12_0089, Level::Read), (0x0116, Level::Write)];
        all.iter().find(|a| self.mask & a.0 == a.0).map_or(Level::Special, |a| a.1)
    }
}
/// The general rights, as those of files.
fn plain(mask: u32) -> u32 {
    let general = [(0x1000_0000, 0x1f_01ff), (0x8000_0000, 0x12_0089), (0x4000_0000, 0x12_0116), (0x2000_0000, 0x12_00a0)];
    general.iter().filter(|g| mask & g.0 != 0).fold(mask & 0x0fff_ffff, |m, g| m | g.1)
}
unsafe fn name(sid: PSID) -> String {
    unsafe {
        let (mut n, mut nl, mut d, mut dl, mut kind) = ([0u16; 256], 256u32, [0u16; 256], 256u32, SID_NAME_USE(0));
        if LookupAccountSidW(None, sid, Some(PWSTR(n.as_mut_ptr())), &mut nl, Some(PWSTR(d.as_mut_ptr())), &mut dl, &mut kind).is_ok() {
            return text(&n);
        }
        // Somebody who is not here any more.
        let s = std::slice::from_raw_parts(sid.0 as *const u8, GetLengthSid(sid) as usize);
        let parts: Vec<String> = s.get(8..).unwrap_or(&[]).chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]).to_string()).collect();
        format!("S-{}-{}-{}", s[0], s[7], parts.join("-"))
    }
}
/// Who owns it, and what everybody may do. Empty where there are no such things.
pub fn rights(path: &str) -> (String, Vec<Right>) {
    unsafe {
        let (p, what) = (HSTRING::from(path), (OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION).0);
        let mut n = 0;
        let _ = GetFileSecurityW(&p, what, None, 0, &mut n);
        if n == 0 {
            return Default::default();
        }
        // In eights, because it holds addresses.
        let mut b = vec![0u64; n as usize / 8 + 1];
        let d = PSECURITY_DESCRIPTOR(b.as_mut_ptr() as _);
        if !GetFileSecurityW(&p, what, Some(d), n, &mut n).as_bool() {
            return Default::default();
        }
        let (mut sid, mut given) = (PSID::default(), BOOL(0));
        let owner = if GetSecurityDescriptorOwner(d, &mut sid, &mut given).is_ok() && !sid.is_invalid() { name(sid) } else { String::new() };
        let (mut acl, mut there) = (std::ptr::null_mut::<ACL>(), BOOL(0));
        let mut out: Vec<Right> = vec![];
        if GetSecurityDescriptorDacl(d, &mut there, &mut acl, &mut given).is_err() || !there.as_bool() || acl.is_null() {
            return (owner, out);
        }
        for i in 0..(*acl).AceCount as u32 {
            let mut a: *mut c_void = std::ptr::null_mut();
            if GetAce(acl, i, &mut a).is_err() {
                continue;
            }
            let ace = &*(a as *const ACCESS_ALLOWED_ACE);
            const ONLY_BELOW: u8 = 8;
            // Allowed or denied; the others are for watching.
            if ace.Header.AceType > 1 || ace.Header.AceFlags & ONLY_BELOW != 0 {
                continue;
            }
            let (who, denied) = (name(PSID(&ace.SidStart as *const _ as _)), ace.Header.AceType == 1);
            match out.iter_mut().find(|r| r.who == who && r.denied == denied) {
                Some(r) => r.mask |= plain(ace.Mask),
                None => out.push(Right { who, mask: plain(ace.Mask), denied }),
            }
        }
        (owner, out)
    }
}

/// Who signed a program, and whether that still holds. `None` without a signature of its own.
pub fn signed(path: &str) -> Option<(String, bool)> {
    let p = HSTRING::from(path);
    let who = unsafe {
        let (mut store, mut msg) = (HCERTSTORE::default(), std::ptr::null_mut::<c_void>());
        CryptQueryObject(CERT_QUERY_OBJECT_FILE, p.as_ptr() as _, CERT_QUERY_CONTENT_FLAG_PKCS7_SIGNED_EMBED, CERT_QUERY_FORMAT_FLAG_BINARY, 0, None, None, None, Some(&mut store), Some(&mut msg), None).ok()?;
        let find = || -> Option<String> {
            let mut n = 0;
            CryptMsgGetParam(msg, CMSG_SIGNER_INFO_PARAM, 0, None, &mut n).ok()?;
            let mut b = vec![0u64; n as usize / 8 + 1];
            CryptMsgGetParam(msg, CMSG_SIGNER_INFO_PARAM, 0, Some(b.as_mut_ptr() as _), &mut n).ok()?;
            let s = &*(b.as_ptr() as *const CMSG_SIGNER_INFO);
            let i = CERT_INFO { Issuer: s.Issuer, SerialNumber: s.SerialNumber, ..Default::default() };
            let c = CertFindCertificateInStore(store, X509_ASN_ENCODING | PKCS_7_ASN_ENCODING, 0, CERT_FIND_SUBJECT_CERT, Some(&i as *const _ as _), None);
            if c.is_null() {
                return None;
            }
            let mut name = [0u16; 256];
            CertGetNameStringW(c, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, None, Some(&mut name));
            let _ = CertFreeCertificateContext(Some(c));
            Some(text(&name))
        };
        let who = find();
        let _ = CryptMsgClose(Some(msg));
        let _ = CertCloseStore(Some(store), 0);
        who?
    };
    unsafe {
        let mut file = WINTRUST_FILE_INFO { cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32, pcwszFilePath: PCWSTR(p.as_ptr()), ..Default::default() };
        let mut d = WINTRUST_DATA { cbStruct: size_of::<WINTRUST_DATA>() as u32, dwUIChoice: WTD_UI_NONE, fdwRevocationChecks: WTD_REVOKE_NONE, dwUnionChoice: WTD_CHOICE_FILE, dwStateAction: WTD_STATEACTION_VERIFY, ..Default::default() };
        d.Anonymous.pFile = &mut file;
        // Nothing is asked of the internet for this.
        d.dwProvFlags = WTD_CACHE_ONLY_URL_RETRIEVAL;
        let mut how = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let none = HWND(INVALID_HANDLE_VALUE.0);
        let good = WinVerifyTrust(none, &mut how, &mut d as *mut _ as _) == 0;
        d.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(none, &mut how, &mut d as *mut _ as _);
        Some((who, good))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_windows_wrote_stays() {
        let c = Compat::read("~ RUNASADMIN GDIDPISCALING DPIUNAWARE WIN7RTM SomethingNew");
        assert_eq!((c.admin, c.scale, c.mode.as_str(), &c.rest[..]), (true, 3, "WIN7RTM", &["SomethingNew".to_string()][..]));
        assert_eq!(Compat::read(&c.write()), c);
        assert_eq!(Compat::read("").write(), "");
        for scale in 0..4 {
            for colours in [0, 8, 16] {
                let c = Compat { scale, colours, small: true, plain_full: true, restart: true, ..Default::default() };
                assert_eq!(Compat::read(&c.write()), c);
            }
        }
    }
    #[test]
    fn it_is_written_and_forgotten_again() {
        let p = format!(r"C:\styled-test-{}\no such program.exe", std::process::id());
        let c = Compat { admin: true, mode: "WIN8RTM".into(), ..Default::default() };
        write(&p, &c).unwrap();
        assert_eq!(read(&p), c);
        write(&p, &Compat::default()).unwrap();
        assert_eq!(reg_text(HKEY_CURRENT_USER, LAYERS, &p), None);
        assert!(fits(&p) && !fits("a.txt"));
    }
    #[test]
    fn rights_have_names() {
        let r = |mask| Right { mask: plain(mask), ..Default::default() }.level();
        assert_eq!((r(0x1000_0000), r(0x1f_01ff), r(0x13_01bf)), (Level::Full, Level::Full, Level::Change));
        assert_eq!((r(0x12_00a9), r(0xa000_0000), r(0x12_0089), r(1)), (Level::Run, Level::Run, Level::Read, Level::Special));
        let (owner, all) = rights(r"C:\Windows\explorer.exe");
        assert!(!owner.is_empty() && !all.is_empty(), "{owner} {all:?}");
        assert!(rights(r"C:\no such file").1.is_empty());
    }
    #[test]
    fn signatures_are_checked() {
        let (who, good) = signed(r"C:\Windows\explorer.exe").expect("Windows signs its own");
        assert!(who.contains("Microsoft") && good);
        assert_eq!(signed(r"C:\Windows\win.ini"), None);
        // Changed afterwards, it does not hold any more.
        let copy = std::env::temp_dir().join(format!("styled-signed-{}.exe", std::process::id()));
        let mut b = std::fs::read(r"C:\Windows\explorer.exe").unwrap();
        b[0x3000] ^= 1;
        std::fs::write(&copy, b).unwrap();
        let bad = signed(&copy.to_string_lossy());
        let _ = std::fs::remove_file(&copy);
        assert!(matches!(bad, Some((_, false))), "{bad:?}");
    }
}
