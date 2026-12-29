//! Replacing the manager's own program with a newer one.
//!
//! Windows doesn't allow a running program to be overwritten, but does allow renaming it. So the
//! running files move aside to <name>.old, and the next start removes those.
use crate::{install::unpack_with, why, Result};
use std::{fs, path::{Path, PathBuf}};

fn with(path: &Path, ending: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(ending);
    name.into()
}

/// The zip holds one .exe, which takes the running program's name, and maybe .dll files for beside it.
pub fn replace(exe: &Path, zip: &[u8]) -> Result<()> {
    let dir = exe.parent().ok_or("The manager's folder was not found.")?;
    let (mut files, mut programs) = (Vec::new(), 0);
    let unpacked = unpack_with(zip, |path| {
        let to = match path.extension().map(|e| e.to_ascii_lowercase()) {
            Some(e) if e == "exe" => { programs += 1; exe.to_path_buf() }
            Some(e) if e == "dll" => dir.join(path.file_name().unwrap()),
            _ => return Ok(None),
        };
        let new = with(&to, ".new");
        files.push(to);
        Ok(Some(new))
    });
    let ready = unpacked.and_then(|_| if programs == 1 { Ok(()) } else { Err("The manager's update doesn't hold one program.".into()) })
        .and_then(|_| swap(&files));
    if ready.is_err() { for file in &files { let _ = fs::remove_file(with(file, ".new")); } }
    ready.map_err(why("The manager could not update itself, so it stays on this version"))
}

/// Puts every <file>.new in place, or leaves everything as it was.
fn swap(files: &[PathBuf]) -> Result<()> {
    let mut moved: Vec<(&PathBuf, bool)> = Vec::new();
    for file in files {
        let old = with(file, ".old");
        let _ = fs::remove_file(&old);
        let had = file.exists();
        let step = if had { fs::rename(file, &old) } else { Ok(()) }.and_then(|_| {
            fs::rename(with(file, ".new"), file).inspect_err(|_| if had { let _ = fs::rename(&old, file); })
        });
        if let Err(e) = step {
            for (file, had) in moved.into_iter().rev() {
                let _ = fs::remove_file(file);
                if had { let _ = fs::rename(with(file, ".old"), file); }
            }
            return Err(e.to_string());
        }
        moved.push((file, had));
    }
    Ok(())
}

/// Removes what an update left behind. It can fail while the earlier program is still closing, so
/// it is worth trying again. True: nothing is left.
pub fn clean_up(exe: &Path) -> bool {
    let Some(dir) = exe.parent() else { return true };
    let mut clean = true;
    for file in [exe.to_path_buf(), dir.join("WebView2Loader.dll")] {
        let old = with(&file, ".old");
        if old.exists() && fs::remove_file(&old).is_err() { clean = false; }
    }
    clean
}

/// After an update of an installed copy: Windows lists the version that the installer wrote, so
/// bring that up to date. A copy that wasn't installed isn't in that list, and nothing changes.
#[cfg(windows)]
pub fn show_version(exe: &Path, product: &str, version: &str) {
    use winreg::{enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE}, RegKey};
    let entry = format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{product}");
    let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(entry, KEY_READ | KEY_WRITE) else { return };
    let folder: String = key.get_value("InstallLocation").unwrap_or_default();
    let same = |a: &Path, b: &Path| matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b);
    if exe.parent().is_some_and(|dir| same(dir, Path::new(folder.trim_matches('"')))) {
        let _ = key.set_value("DisplayVersion", &version);
    }
}

#[cfg(not(windows))]
pub fn show_version(_: &Path, _: &str, _: &str) {}
