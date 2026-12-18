use crate::R;
use std::{
    collections::BTreeMap,
    env, fs,
    io::{self, IsTerminal},
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    ptr,
    sync::{LazyLock, OnceLock},
};
use windows_sys::Win32::{
    Foundation::*,
    Globalization::*,
    System::{Com::*, Diagnostics::ToolHelp::*, Registry::*, Threading::*},
    UI::Shell::*,
};
const LANGS: [&str; 4] = ["fr", "en", "de", "es"];
static LANG: OnceLock<usize> = OnceLock::new();
static MESSAGES: LazyLock<BTreeMap<String, String>> = LazyLock::new(|| {
    let files = [
        include_str!("../locales/fr.json"),
        include_str!("../locales/en.json"),
        include_str!("../locales/de.json"),
        include_str!("../locales/es.json"),
    ];
    serde_json::from_str(files[*LANG.get_or_init(|| 1)]).expect("embedded translations")
});
pub fn text(key: &str, values: &[String]) -> String {
    let mut msg = MESSAGES.get(key).map_or(key, |v| v).to_owned();
    for (i, v) in values.iter().enumerate() {
        msg = msg.replace(&format!("{{{i}}}"), v);
    }
    msg
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn languages() -> Vec<String> {
    // The first Win32 call returns the required length of the double-null-terminated list.
    unsafe {
        let (mut n, mut len) = (0, 0);
        if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut n, ptr::null_mut(), &mut len) == 0
            || len == 0
            || len > 65536
        {
            return vec![];
        }
        let mut buf = vec![0; len as usize];
        if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut n, buf.as_mut_ptr(), &mut len) == 0 {
            return vec![];
        }
        buf.split(|v| *v == 0)
            .filter(|s| !s.is_empty())
            .map(String::from_utf16_lossy)
            .collect()
    }
}
fn select(tags: Vec<String>) -> usize {
    tags.iter()
        .find_map(|s| {
            LANGS.iter().position(|l| {
                l.eq_ignore_ascii_case(s.trim().split(['-', '_']).next().unwrap_or(""))
            })
        })
        .unwrap_or(1)
}
pub fn configure(args: &[String]) {
    let mut requested = env::var("WOW_FOREVER_LANG").unwrap_or_else(|_| "auto".into());
    for (i, s) in args.iter().enumerate() {
        if s == "--lang" {
            if let Some(v) = args.get(i + 1) {
                requested = v.clone()
            }
        } else if let Some(v) = s.strip_prefix("--lang=") {
            requested = v.into()
        }
    }
    let _ = LANG.set(select(if requested == "auto" {
        languages()
    } else {
        vec![requested]
    }));
}
fn registry(key: &str) -> Option<PathBuf> {
    unsafe {
        let mut data = vec![0u16; 32768];
        let mut len = (data.len() * 2) as u32;
        if RegGetValueW(
            HKEY_LOCAL_MACHINE,
            wide(key).as_ptr(),
            wide("InstallPath").as_ptr(),
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            data.as_mut_ptr().cast(),
            &mut len,
        ) != 0
        {
            return None;
        }
        Some(PathBuf::from(std::ffi::OsString::from_wide(
            &data[..data.iter().position(|x| *x == 0)?],
        )))
    }
}
fn choose() -> Option<PathBuf> {
    unsafe {
        let hr = CoInitializeEx(ptr::null(), COINIT_APARTMENTTHREADED as u32);
        let mut title = wide(&tr!("choose"));
        let mut display = [0u16; 260];
        let mut info: BROWSEINFOW = std::mem::zeroed();
        info.lpszTitle = title.as_mut_ptr();
        info.pszDisplayName = display.as_mut_ptr();
        info.ulFlags = BIF_RETURNONLYFSDIRS
            | if hr >= 0 {
                BIF_NEWDIALOGSTYLE | BIF_EDITBOX
            } else {
                0
            };
        let id = SHBrowseForFolderW(&info);
        let mut result = None;
        if !id.is_null() {
            let mut buf = vec![0u16; 32768];
            if SHGetPathFromIDListEx(id, buf.as_mut_ptr(), buf.len() as u32, 0) != 0 {
                result = Some(PathBuf::from(std::ffi::OsString::from_wide(
                    &buf[..buf.iter().position(|x| *x == 0).unwrap_or(buf.len())],
                )))
            }
            CoTaskMemFree(id.cast());
        }
        if hr >= 0 {
            CoUninitialize()
        }
        result
    }
}
fn standard(base: &Path) -> Option<PathBuf> {
    [
        base.to_path_buf(),
        base.join("Interface/AddOns"),
        base.join("_forever_/Interface/AddOns"),
    ]
    .into_iter()
    .find(|p| p.ends_with("_forever_/Interface/AddOns") && p.is_dir())
}
pub fn locate(custom: Option<PathBuf>) -> R<PathBuf> {
    if let Some(p) = custom {
        return Ok(std::path::absolute(p)?);
    }
    let pref = PathBuf::from(env::var_os("LOCALAPPDATA").ok_or_else(|| tr!("locate_fail"))?)
        .join("WoWForeverAddonUpdater/installation.txt");
    let locations = [
        fs::read_to_string(&pref)
            .ok()
            .map(|s| PathBuf::from(s.trim_start_matches('\u{feff}').trim())),
        env::var_os("WOW_FOREVER_ADDONS").map(PathBuf::from),
        env::var_os("ProgramFiles(x86)").map(|p| PathBuf::from(p).join("World of Warcraft")),
        registry(r"SOFTWARE\WOW6432Node\Blizzard Entertainment\World of Warcraft"),
        registry(r"SOFTWARE\Blizzard Entertainment\World of Warcraft"),
    ];
    if let Some(p) = locations.iter().flatten().find_map(|p| standard(p)) {
        return Ok(std::path::absolute(p)?);
    }
    if io::stdin().is_terminal() {
        if let Some(p) = choose().and_then(|p| standard(&p)) {
            game_info(&p)?;
            fs::create_dir_all(pref.parent().unwrap())?;
            fs::write(&pref, p.to_string_lossy().as_bytes())?;
            return Ok(p);
        }
    }
    Err(tr!("locate_fail").into())
}
pub fn game_info(root: &Path) -> R<(String, String)> {
    ensure!(
        root.is_dir() && root.ends_with("_forever_/Interface/AddOns"),
        "no_game",
        root.display()
    );
    for p in root.ancestors().take(3) {
        ensure!(!crate::files::reparse(p)?, "game_redirect", p.display())
    }
    let b = fs::read_to_string(
        root.ancestors()
            .nth(3)
            .ok_or_else(|| tr!("no_build"))?
            .join(".build.info"),
    )?;
    let mut rows = b.trim_start_matches('\u{feff}').lines();
    let heads = rows
        .next()
        .unwrap_or("")
        .split('|')
        .map(|s| s.split('!').next().unwrap_or(""))
        .collect::<Vec<_>>();
    for row in rows {
        let d: BTreeMap<_, _> = heads.iter().copied().zip(row.split('|')).collect();
        if d.get("Product") == Some(&"wowf") && d.get("Active") == Some(&"1") {
            let nums = d
                .get("Version")
                .unwrap_or(&"")
                .split('.')
                .map(str::parse::<u32>)
                .collect::<Result<Vec<_>, _>>()?;
            if let [a, b, c, _] = nums[..] {
                ensure!(a < 100 && b < 100 && c < 100, "no_build");
                return Ok((
                    format!("{a}.{b}.{c}"),
                    (a * 10000 + b * 100 + c).to_string(),
                ));
            }
        }
    }
    Err(tr!("no_build").into())
}
struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
pub fn game_closed(root: &Path) -> R<()> {
    let target = root
        .ancestors()
        .nth(2)
        .ok_or_else(|| tr!("no_game", root.display()))?
        .canonicalize()?;
    // Never stop any process. A WoW running from a separate installation can stay open.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error().into());
        }
        let snap = Handle(snap);
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of_val(&e) as u32;
        if Process32FirstW(snap.0, &mut e) == 0 {
            return Err(io::Error::last_os_error().into());
        }
        loop {
            let n = String::from_utf16_lossy(
                &e.szExeFile[..e
                    .szExeFile
                    .iter()
                    .position(|&x| x == 0)
                    .unwrap_or(e.szExeFile.len())],
            );
            if n.eq_ignore_ascii_case("Wow.exe") {
                let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, e.th32ProcessID);
                ensure!(!h.is_null(), "close_game");
                let h = Handle(h);
                let mut buf = vec![0u16; 32768];
                let mut size = buf.len() as u32;
                ensure!(
                    QueryFullProcessImageNameW(h.0, 0, buf.as_mut_ptr(), &mut size) != 0,
                    "close_game"
                );
                let exe = PathBuf::from(std::ffi::OsString::from_wide(&buf[..size as usize]));
                let dir = exe.parent().and_then(|p| p.canonicalize().ok());
                ensure!(
                    dir.is_some_and(|p| !p
                        .to_string_lossy()
                        .eq_ignore_ascii_case(&target.to_string_lossy())),
                    "close_game"
                );
            }
            if Process32NextW(snap.0, &mut e) == 0 {
                if GetLastError() != ERROR_NO_MORE_FILES {
                    return Err(io::Error::last_os_error().into());
                }
                break;
            }
        }
    }
    Ok(())
}
pub fn help() {
    println!("{}\n\n{}: WoW-Forever-Addon-Updater.exe [--check] [--addons-dir PATH] [--backup-dir PATH] [--sources FILE] [--lang auto|fr|en|de|es]",tr!("description"),tr!("usage"));
    for (opt, key) in [
        ("-h, --help", "help_help"),
        ("--version", "help_version"),
        ("--check", "help_check"),
        ("--addons-dir PATH", "help_folder"),
        ("--backup-dir PATH", "help_backup"),
        ("--sources FILE", "help_sources"),
        ("--lang LANG", "help_lang"),
    ] {
        println!("  {opt:<22} {}", text(key, &[]));
    }
    println!("  --recovery-status      Offline JSON preview (requires --addons-dir PATH)");
    println!("  --restore-interrupted Restore an interrupted transaction (requires --addons-dir PATH)");
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn locale_fallback() {
        assert_eq!(select(vec!["it-IT".into(), "fr-BE".into()]), 0);
        assert_eq!(select(vec!["ja-JP".into()]), 1);
        assert_eq!(select(vec!["es_MX".into()]), 3);
    }
}
