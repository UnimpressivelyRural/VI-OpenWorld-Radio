// New in VI OpenWorld Radio, written by an AI (Claude).

//! Which VISE is installed (the version resource of its vise_core.dll, one folder above the plugins folder) and which
//! one its authors released last. Only tells the player: nothing is downloaded or installed.
use std::path::Path;
use std::sync::mpsc::Receiver;

pub const HOME: &str = "https://github.com/letilav0/VISE";
pub const DOWNLOAD: &str = "https://github.com/letilav0/VISE/releases/latest";

/// "v0.9.10" or "0.9.10.0" as numbers; None for anything else.
pub fn parse(version: &str) -> Option<[u32; 4]> {
    let v = version.trim().trim_start_matches(['v', 'V']);
    let v = v.split(['-', '+']).next()?;
    let mut out = [0u32; 4];
    let mut n = 0;
    for part in v.split('.') {
        *out.get_mut(n)? = part.parse().ok()?;
        n += 1;
    }
    (n >= 2).then_some(out)
}
pub fn show(v: [u32; 4]) -> String {
    let s = format!("{}.{}.{}", v[0], v[1], v[2]);
    if v[3] == 0 { s } else { format!("{s}.{}", v[3]) }
}

/// The version of VISE next to the plugins folder `mod_dir`.
#[cfg(windows)]
pub fn installed(mod_dir: &Path) -> Option<[u32; 4]> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO};
    let file = [mod_dir.parent()?, mod_dir].iter().map(|d| d.join("vise_core.dll")).find(|f| f.is_file())?;
    let path: Vec<u16> = file.as_os_str().encode_wide().chain(Some(0)).collect();
    let root: [u16; 2] = [b'\\' as u16, 0];
    unsafe {
        let size = GetFileVersionInfoSizeW(path.as_ptr(), std::ptr::null_mut());
        if size == 0 { return None; }
        let mut data = vec![0u8; size as usize];
        if GetFileVersionInfoW(path.as_ptr(), 0, size, data.as_mut_ptr().cast()) == 0 { return None; }
        let (mut info, mut len) = (std::ptr::null_mut(), 0u32);
        if VerQueryValueW(data.as_ptr().cast(), root.as_ptr(), &mut info, &mut len) == 0
            || (len as usize) < std::mem::size_of::<VS_FIXEDFILEINFO>() { return None; }
        let i = std::ptr::read_unaligned(info as *const VS_FIXEDFILEINFO);
        Some([i.dwFileVersionMS >> 16, i.dwFileVersionMS & 0xffff, i.dwFileVersionLS >> 16, i.dwFileVersionLS & 0xffff])
    }
}
#[cfg(not(windows))]
pub fn installed(_: &Path) -> Option<[u32; 4]> { None }

/// Asks GitHub once, on its own thread.
pub fn latest(wake: impl Fn() + Send + 'static) -> Receiver<Result<[u32; 4], String>> {
    let (tell, answer) = std::sync::mpsc::channel();
    std::thread::spawn(move || { let _ = tell.send(ask()); wake(); });
    answer
}

#[cfg(windows)]
fn ask() -> Result<[u32; 4], String> {
    let (status, body) = crate::http::Http::new()?
        .send("api.github.com", "GET", "/repos/letilav0/VISE/releases/latest", "Accept: application/vnd.github+json", &[])?;
    if status != 200 { return Err(format!("GitHub answered {status}")); }
    let json: serde_json::Value = serde_json::from_slice(&body).map_err(|e| e.to_string())?;
    json["tag_name"].as_str().and_then(parse).ok_or_else(|| "no version number in GitHub's answer".into())
}
#[cfg(not(windows))]
fn ask() -> Result<[u32; 4], String> { Err("checked on Windows only".into()) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions_compare_by_number() {
        assert!(parse("v0.9.10") > parse("0.9.9.0"));
        assert!(parse("v0.10.0") > parse("v0.9.10"));
        assert_eq!(parse("v0.9.5"), parse("0.9.5.0"));
        assert_eq!(parse("v1.0.0-rc.1"), Some([1, 0, 0, 0]));
        assert_eq!(parse("latest"), None);
        assert_eq!(show([0, 9, 10, 0]), "0.9.10");
    }
}
