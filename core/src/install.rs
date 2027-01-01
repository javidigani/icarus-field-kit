//! Changing a mod's folder. Nothing is ever deleted outright: the folder that was there, and the
//! mod's saved files, go into a backup first. The window doesn't offer those: they are there to undo
//! a change that fails, and to get files back by hand.
//!
//! ue4ss/Mods/<Folder>/mod-manager.json   which version is installed, and which files came with it
//! ue4ss/Mods/<Folder>_*                  files the mod saves beside its folder
//! ue4ss/IcarusFieldKit/backups/<Folder>/<id>/{info.json, mod/, kept/}
//!
//! A mod's folder can still have one of its earlier names, and so can the one in a zip. Whichever
//! version is installed, its folder and the saved files end up under the name that version uses.
use crate::{catalog::{self, ModInfo}, releases, switch, why, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs, io,
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub const MARKER: &str = "mod-manager.json";
const FLAG: &str = "enabled.txt";
const KEEP_BACKUPS: usize = 5;
const MAX_UNPACKED: u64 = 400 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Marker {
    pub version: String,
    /// Paths inside the folder, with forward slashes.
    pub files: BTreeSet<String>,
    /// For a test version: the backup from right before the first one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Backup {
    pub id: String,
    /// None: a copy that was installed by hand.
    pub version: Option<String>,
    pub at: u64,
    /// The folder it was in, which is the old name for a copy from before the rename.
    pub folder: String,
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub struct Place { pub ue4ss: PathBuf }

impl Place {
    /// Takes over the manager's own folder from before it was renamed, with the backups in it.
    pub fn open(ue4ss: PathBuf) -> Self {
        let me = Place { ue4ss };
        let old = me.ue4ss.join("IcarusVanillaPlus");
        if old.is_dir() && !me.own().exists() && fs::rename(&old, me.own()).is_ok() {
            for info in catalog::MODS {
                for name in info.old_folders {
                    let _ = fs::rename(me.own().join("backups").join(name), me.backups_of(info));
                }
            }
        }
        me
    }
    pub fn mods(&self) -> PathBuf { self.ue4ss.join("Mods") }
    fn own(&self) -> PathBuf { self.ue4ss.join("IcarusFieldKit") }
    fn backups_of(&self, info: &ModInfo) -> PathBuf { self.own().join("backups").join(info.folder) }

    fn has(&self, folder: &str) -> bool { !folder.is_empty() && self.mods().join(folder).join("Scripts/main.lua").is_file() }

    /// The folder the mod is in now: under its name, or else under one from before it was renamed.
    pub fn folder(&self, info: &ModInfo) -> Option<&'static str> {
        info.names().into_iter().find(|f| self.has(f))
    }
    pub fn marker(&self, folder: &str) -> Option<Marker> { read_marker(&self.mods().join(folder)) }

    /// Files the mod keeps beside its folder.
    fn kept(&self, folder: &str) -> Result<Vec<PathBuf>> {
        let prefix = format!("{folder}_");
        let mut found = Vec::new();
        for entry in fs::read_dir(self.mods()).map_err(why("Could not read the Mods folder"))? {
            let entry = entry.map_err(why("Could not read the Mods folder"))?;
            if entry.path().is_file() && entry.file_name().to_string_lossy().starts_with(&prefix) {
                found.push(entry.path());
            }
        }
        Ok(found)
    }

    pub fn backups(&self, info: &ModInfo) -> Vec<Backup> {
        let mut all: Vec<Backup> = fs::read_dir(self.backups_of(info)).into_iter().flatten().flatten()
            .filter_map(|e| serde_json::from_str(&fs::read_to_string(e.path().join("info.json")).ok()?).ok())
            .collect();
        all.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| b.id.cmp(&a.id)));
        all
    }

    /// An empty folder to build the new version in, on the same drive as the Mods folder.
    fn staging(&self) -> Result<PathBuf> {
        let dir = self.own().join("staging");
        if dir.exists() { fs::remove_dir_all(&dir).map_err(why("Could not clear the work folder"))?; }
        fs::create_dir_all(&dir).map_err(why("Could not make the work folder"))?;
        Ok(dir)
    }

    pub fn install(&self, info: &ModInfo, version: &str, zip: &[u8]) -> Result<()> {
        let staging = self.staging()?;
        let (target, files) = unpack(zip, &info.names(), &staging)?;
        let new = staging.join(target);
        if let Some(current) = self.folder(info) {
            let old = self.mods().join(current);
            for file in player_files(&old)? {
                if !files.contains(&file) { copy(&old.join(&file), &new.join(&file))?; }
            }
        }
        let test = |v: &str| releases::version(v).is_some_and(|v| releases::is_test(&v));
        let folder = self.folder(info);
        let current = folder.and_then(|f| self.marker(f));
        let was_test = current.as_ref().is_some_and(|m| test(&m.version));
        let before = current.as_ref().and_then(|m| m.before.clone());
        let mut marker = Marker { version: version.into(), files, before: before.clone().filter(|_| test(version)) };
        write_json(&new.join(MARKER), &marker)?;
        // A published version may not be able to read what a newer test version saved.
        let older = current.as_ref().is_some_and(|m| releases::version(version) < releases::version(&m.version));
        let then = match before { Some(id) if was_test && !test(version) && older => self.saved_then(info, &id, target)?, _ => None };
        self.swap(info, target, &new)?;
        if test(version) && !was_test && folder.is_some() {
            marker.before = self.backups(info).into_iter().find(|b| Some(b.folder.as_str()) == folder).map(|b| b.id);
            write_json(&self.mods().join(target).join(MARKER), &marker)?;
        }
        if let Some(files) = then {
            let failed = "The published version is in place, but its saved files could not all be put back";
            for file in self.kept(target)? { fs::remove_file(file).map_err(why(failed))?; }
            for (name, bytes) in files { fs::write(self.mods().join(name), bytes).map_err(why(failed))?; }
        }
        Ok(())
    }

    /// The saved files in a backup, under the names that the folder `target` uses. None: the backup is gone.
    fn saved_then(&self, info: &ModInfo, id: &str, target: &str) -> Result<Option<Vec<(String, Vec<u8>)>>> {
        let Some(backup) = self.backups(info).into_iter().find(|b| b.id == id) else { return Ok(None) };
        let kept = self.backups_of(info).join(id).join("kept");
        let files = all_files(&kept)?.into_iter().map(|file| {
            let bytes = fs::read(kept.join(&file)).map_err(why("Could not read the saved files"))?;
            Ok((format!("{target}{}", file.strip_prefix(&backup.folder).unwrap_or(&file)), bytes))
        }).collect::<Result<_>>()?;
        Ok(Some(files))
    }

    /// Puts `new` in place as the folder `target`, and keeps the mod on or off as it was. A new mod
    /// starts on. Copies under the mod's other names move out too, or UE4SS would run both.
    fn swap(&self, info: &ModInfo, target: &'static str, new: &Path) -> Result<()> {
        let mods = self.mods();
        // An empty folder can stay behind when another program has it open.
        let there: Vec<&str> = info.names().into_iter()
            .filter(|f| all_files(&mods.join(f)).map_or(mods.join(f).exists(), |files| !files.is_empty())).collect();
        let on = there.is_empty() || there.iter().any(|f| switch::is_on(&mods, f));
        let mut moved: Vec<(&str, PathBuf)> = Vec::new();
        let placed = (|| {
            for folder in &there { moved.push((folder, self.back_up(info, folder)?)); }
            move_folder(new, &mods.join(target)).map_err(why("Could not put the new version in place"))
        })();
        if let Err(e) = placed {
            for (folder, dir) in moved {
                move_folder(&dir.join("mod"), &mods.join(folder))
                    .map_err(why(format!("The change failed. Your mod is safe in {}", dir.display())))?;
                let _ = fs::remove_dir_all(dir);
            }
            return Err(format!("{e}. Nothing was changed."));
        }
        for other in there.iter().filter(|f| **f != target) { switch::set(&mods, other, false)?; }
        for other in info.names().into_iter().filter(|f| *f != target) { self.rename_kept(info, other, target)?; }
        switch::set(&mods, target, on)?;
        self.prune(info);
        Ok(())
    }

    /// Gives saved files from under one of the mod's other names the name its code now looks for. A file
    /// that already has that name wins, and the other one is kept in the manager's folder.
    fn rename_kept(&self, info: &ModInfo, other: &str, target: &str) -> Result<()> {
        for file in self.kept(other)? {
            let name = file.file_name().unwrap().to_string_lossy().into_owned();
            let mut to = self.mods().join(format!("{target}{}", &name[other.len()..]));
            if to.exists() {
                let spare = self.own().join("replaced-files").join(info.folder);
                fs::create_dir_all(&spare).map_err(why("Could not make a folder"))?;
                to = spare.join(format!("{}-{name}", now()));
            }
            fs::rename(&file, &to).map_err(why(format!("Could not rename {name}")))?;
        }
        Ok(())
    }

    /// Moves one of the mod's folders into a new backup, with copies of its saved files.
    fn back_up(&self, info: &ModInfo, folder: &str) -> Result<PathBuf> {
        let live = self.mods().join(folder);
        let version = self.marker(folder).map(|m| m.version);
        let at = now();
        let home = self.backups_of(info);
        let label = version.as_deref().unwrap_or("by-hand");
        let id = (0..).map(|n| format!("{at}-{n}-{label}")).find(|id| !home.join(id).exists()).unwrap();
        let dir = home.join(&id);
        fs::create_dir_all(dir.join("kept")).map_err(why("Could not make a backup"))?;
        let filled = (|| {
            for file in self.kept(folder)? {
                copy(&file, &dir.join("kept").join(file.file_name().unwrap()))?;
            }
            write_json(&dir.join("info.json"), &Backup { id, version, at, folder: folder.into() })?;
            move_folder(&live, &dir.join("mod")).map_err(why("Could not replace the mod"))
        })();
        if let Err(e) = filled {
            let _ = fs::remove_dir_all(&dir);
            return Err(e);
        }
        Ok(dir)
    }

    /// Copies installed by hand are never dropped, because they can't be downloaded again.
    fn prune(&self, info: &ModInfo) {
        let before = self.folder(info).and_then(|f| self.marker(f)).and_then(|m| m.before);
        for old in self.backups(info).into_iter().filter(|b| b.version.is_some() && Some(&b.id) != before.as_ref()).skip(KEEP_BACKUPS) {
            let _ = fs::remove_dir_all(self.backups_of(info).join(old.id));
        }
    }
}

/// UE4SS into a Win64 folder that has none.
pub fn install_ue4ss(win64: &Path, zip: &[u8]) -> Result<()> {
    if has_ue4ss(win64) { return Err("UE4SS is already there, so it was left alone.".into()); }
    let staging = win64.join("ue4ss-download");
    if staging.exists() { fs::remove_dir_all(&staging).map_err(why("Could not clear the work folder"))?; }
    unpack_all(zip, &staging)?;
    let placed = fs::rename(staging.join("ue4ss"), win64.join("ue4ss"))
        .and_then(|_| fs::rename(staging.join("dwmapi.dll"), win64.join("dwmapi.dll")));
    let _ = fs::remove_dir_all(&staging);
    placed.map_err(why("Could not put UE4SS in place"))
}

/// Any trace of a UE4SS, in the current or the older layout.
pub fn has_ue4ss(win64: &Path) -> bool {
    ["ue4ss", "UE4SS.dll", "dwmapi.dll", "xinput1_3.dll"].iter().any(|n| win64.join(n).exists())
}

fn read_marker(dir: &Path) -> Option<Marker> {
    serde_json::from_str(&fs::read_to_string(dir.join(MARKER)).ok()?).ok()
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let text = serde_json::to_string_pretty(value).map_err(why("Could not write a file"))?;
    fs::write(path, text).map_err(why(format!("Could not write {}", path.display())))
}

fn copy(from: &Path, to: &Path) -> Result<()> {
    if let Some(dir) = to.parent() { fs::create_dir_all(dir).map_err(why("Could not make a folder"))?; }
    fs::copy(from, to).map(|_| ()).map_err(why(format!("Could not copy {}", from.display())))
}

/// Windows doesn't move a folder while any program has it open, even if only to show it. Its files
/// can still move one by one then, and an empty folder may stay behind.
fn move_folder(from: &Path, to: &Path) -> Result<()> {
    remove_empty(to);
    if fs::rename(from, to).is_ok() { return Ok(()); }
    move_files(from, to)
}

/// All of the files, or none.
fn move_files(from: &Path, to: &Path) -> Result<()> {
    let files = all_files(from)?;
    for (done, file) in files.iter().enumerate() {
        let (old, new) = (from.join(file), to.join(file));
        let moved = fs::create_dir_all(new.parent().unwrap()).and_then(|_| fs::rename(&old, &new));
        if let Err(e) = moved {
            for file in &files[..done] {
                fs::rename(to.join(file), from.join(file)).map_err(why(format!("Some of the mod's files are now in {}", to.display())))?;
            }
            remove_empty(to);
            return Err(format!("Another program is using {}. Close it and try again. ({e})", old.display()));
        }
    }
    remove_empty(from);
    Ok(())
}

/// Removes a folder if there are no files in it.
fn remove_empty(dir: &Path) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.file_type().is_ok_and(|t| t.is_dir()) { remove_empty(&entry.path()); }
    }
    let _ = fs::remove_dir(dir);
}

/// Every file under `dir`, as paths with forward slashes. Links are not followed.
fn all_files(dir: &Path) -> Result<Vec<String>> {
    fn walk(dir: &Path, prefix: &str, found: &mut Vec<String>) -> io::Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
            let kind = entry.file_type()?;
            if kind.is_dir() { walk(&entry.path(), &format!("{name}/"), found)?; }
            else if kind.is_file() { found.push(name); }
        }
        Ok(())
    }
    let mut found = Vec::new();
    walk(dir, "", &mut found).map_err(why(format!("Could not read {}", dir.display())))?;
    Ok(found)
}

/// Files that did not come with the installed version. In a copy installed by hand that can't be
/// told, so it is every file.
fn player_files(dir: &Path) -> Result<Vec<String>> {
    let packaged = read_marker(dir).map(|m| m.files).unwrap_or_default();
    Ok(all_files(dir)?.into_iter()
        .filter(|f| f != MARKER && f != FLAG && !packaged.contains(f))
        .collect())
}

pub(crate) fn unpack_with(zip: &[u8], mut target: impl FnMut(&Path) -> Result<Option<PathBuf>>) -> Result<()> {
    let bad = "The zip can't be read";
    let mut archive = zip::ZipArchive::new(io::Cursor::new(zip)).map_err(why(bad))?;
    let mut left = MAX_UNPACKED;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(why(bad))?;
        let path = entry.enclosed_name().ok_or("The zip has a file with an unsafe path.")?;
        if path.components().any(|c| !matches!(c, Component::Normal(_))) || entry.is_symlink() {
            return Err("The zip has a file with an unsafe path.".into());
        }
        if entry.is_dir() { continue; }
        let Some(to) = target(&path)? else { continue };
        fs::create_dir_all(to.parent().unwrap()).map_err(why("Could not make a folder"))?;
        let mut out = fs::File::create(&to).map_err(why("Could not write a file"))?;
        let wrote = io::copy(&mut io::Read::take(&mut entry, left + 1), &mut out).map_err(why("Could not write a file"))?;
        left = left.checked_sub(wrote).ok_or("The zip is too large.")?;
    }
    Ok(())
}

fn unpack_all(zip: &[u8], to: &Path) -> Result<()> {
    unpack_with(zip, |path| Ok(Some(to.join(path))))
}

/// A mod's zip holds its folder, under one of its names, and may have files such as LICENSE beside it,
/// which are skipped. Returns the folder's name and its files.
fn unpack(zip: &[u8], names: &[&'static str], to: &Path) -> Result<(&'static str, BTreeSet<String>)> {
    let mut files = BTreeSet::new();
    let mut folder = None;
    unpack_with(zip, |path| {
        let parts: Vec<String> = path.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
        if parts.len() == 1 { return Ok(None); }
        let name = names.iter().copied().find(|n| *n == parts[0]);
        if name.is_none() || *folder.get_or_insert(name) != name {
            return Err(format!("The zip holds more than {}, so it was not installed.", names[0]));
        }
        files.insert(parts[1..].join("/"));
        Ok(Some(to.join(path)))
    })?;
    let folder = folder.flatten().filter(|_| files.contains("Scripts/main.lua"))
        .ok_or_else(|| format!("The zip doesn't hold {}.", names[0]))?;
    files.remove(FLAG);
    Ok((folder, files))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_all_files_or_none() {
        let root = std::env::temp_dir().join(format!("imm-move-{}", std::process::id()));
        let (from, to) = (root.join("from"), root.join("to"));
        for file in ["a.lua", "Scripts/b.lua", "Scripts/more/c.lua"] {
            fs::create_dir_all(from.join(file).parent().unwrap()).unwrap();
            fs::write(from.join(file), file).unwrap();
        }
        let before = all_files(&from).unwrap();
        // Something is in the way of one file.
        fs::create_dir_all(to.join("Scripts/b.lua/x")).unwrap();
        fs::write(to.join("Scripts/b.lua/x/y"), "").unwrap();
        assert!(move_files(&from, &to).unwrap_err().contains("b.lua"));
        assert_eq!(all_files(&from).unwrap(), before);
        fs::remove_dir_all(&to).unwrap();
        move_files(&from, &to).unwrap();
        assert_eq!((all_files(&to).unwrap().len(), from.exists()), (3, false));
        fs::remove_dir_all(&root).unwrap();
    }
}
