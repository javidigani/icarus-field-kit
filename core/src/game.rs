//! Finding Icarus, and telling whether it is running.
#[cfg(windows)]
use crate::why;
use crate::Result;
use std::path::{Path, PathBuf};

pub const APP_ID: &str = "1149460";

/// The folder that holds the game's exe, for an Icarus folder as Steam names it.
pub fn win64(icarus: &Path) -> PathBuf {
    icarus.join("Icarus").join("Binaries").join("Win64")
}

pub fn is_icarus(icarus: &Path) -> bool {
    win64(icarus).join("Icarus-Win64-Shipping.exe").is_file()
}

/// Accepts the Icarus folder or any folder inside it, down to Win64.
pub fn from_chosen(folder: &Path) -> Option<PathBuf> {
    folder.ancestors().take(4).find(|p| is_icarus(p)).map(Path::to_path_buf)
}

/// Library folders named in Steam's libraryfolders.vdf.
pub fn libraries(vdf: &str) -> Vec<PathBuf> {
    vdf.lines()
        .filter_map(|line| {
            let mut parts = line.split('"').skip(1).step_by(2);
            (parts.next()? == "path").then(|| parts.next()).flatten()
        })
        .map(|p| PathBuf::from(p.replace("\\\\", "\\")))
        .collect()
}

pub fn find_in_steam(steam: &Path) -> Option<PathBuf> {
    let vdf = std::fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf")).unwrap_or_default();
    std::iter::once(steam.to_path_buf())
        .chain(libraries(&vdf))
        .map(|lib| lib.join("steamapps").join("common").join("Icarus"))
        .find(|p| is_icarus(p))
}

#[cfg(windows)]
pub fn find() -> Option<PathBuf> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let steam: String = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey("Software\\Valve\\Steam").ok()?
        .get_value("SteamPath").ok()?;
    find_in_steam(Path::new(&steam))
}

#[cfg(not(windows))]
pub fn find() -> Option<PathBuf> { None }

/// An error means it could not be told, and callers must not change files then.
#[cfg(windows)]
pub fn running() -> Result<bool> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new("tasklist")
        .args(["/FO", "CSV", "/NH"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(why("Could not check whether Icarus is running"))?;
    if !out.status.success() {
        return Err("Could not check whether Icarus is running".into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_lowercase().contains("icarus-win64-shipping"))
}

#[cfg(not(windows))]
pub fn running() -> Result<bool> {
    Ok(false)
}

#[cfg(windows)]
pub fn start() -> Result<()> {
    std::process::Command::new("explorer").arg(format!("steam://rungameid/{APP_ID}"))
        .spawn().map(|_| ()).map_err(why("Could not start Icarus"))
}

#[cfg(not(windows))]
pub fn start() -> Result<()> { Err("Icarus can only be started on Windows.".into()) }
