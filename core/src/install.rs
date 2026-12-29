//! Changing a mod's folder. Nothing is ever deleted outright: the folder that was there, and the
//! mod's saved files, go into a backup first.
//!
//! ue4ss/Mods/<Folder>/mod-manager.json   which version is installed, and which files came with it
//! ue4ss/Mods/<Folder>_*                  files the mod saves beside its folder
//! ue4ss/IcarusVanillaPlus/backups/<Folder>/<id>/{info.json, mod/, kept/}
use crate::{switch, why, Result};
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
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Backup {
    pub id: String,
    /// None: a copy that was installed by hand.
    pub version: Option<String>,
    pub at: u64,
}

/// What happens to a player's saved labels, lists and settings when going back.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Data { Keep, Then }

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub struct Place { pub ue4ss: PathBuf }

impl Place {
    pub fn mods(&self) -> PathBuf { self.ue4ss.join("Mods") }
    fn own(&self) -> PathBuf { self.ue4ss.join("IcarusVanillaPlus") }
    fn backups_of(&self, folder: &str) -> PathBuf { self.own().join("backups").join(folder) }

    pub fn installed(&self, folder: &str) -> bool { self.mods().join(folder).join("Scripts").is_dir() }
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

    pub fn backups(&self, folder: &str) -> Vec<Backup> {
        let mut all: Vec<Backup> = fs::read_dir(self.backups_of(folder)).into_iter().flatten().flatten()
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

    pub fn install(&self, folder: &str, version: &str, zip: &[u8]) -> Result<()> {
        let staging = self.staging()?;
        let files = unpack(zip, folder, &staging)?;
        let new = staging.join(folder);
        let old = self.mods().join(folder);
        if old.exists() {
            for file in player_files(&old)? {
                if !files.contains(&file) { copy(&old.join(&file), &new.join(&file))?; }
            }
        }
        write_json(&new.join(MARKER), &Marker { version: version.into(), files })?;
        self.swap(folder, &new)?;
        Ok(())
    }

    pub fn go_back(&self, folder: &str, id: &str, data: Data) -> Result<()> {
        let backup = self.backups(folder).into_iter().find(|b| b.id == id).ok_or("That copy is gone.")?;
        let from = self.backups_of(folder).join(&backup.id);
        let then = from.join("mod");
        let marker = read_marker(&then);
        let new = self.staging()?.join(folder);
        for file in all_files(&then)? {
            let packaged = marker.as_ref().map_or(true, |m| m.files.contains(&file) || file == MARKER);
            if packaged || data == Data::Then { copy(&then.join(&file), &new.join(&file))?; }
        }
        let current = self.mods().join(folder);
        if data == Data::Keep && current.exists() {
            for file in player_files(&current)? {
                if marker.as_ref().is_some_and(|m| m.files.contains(&file)) { continue; }
                copy(&current.join(&file), &new.join(&file))?;
            }
        }
        // Read the old saved files before the swap, which may drop the oldest backup.
        let mut kept = Vec::new();
        if data == Data::Then {
            for file in all_files(&from.join("kept"))? {
                let bytes = fs::read(from.join("kept").join(&file)).map_err(why("Could not read the saved files"))?;
                kept.push((file, bytes));
            }
        }
        self.swap(folder, &new)?;
        if data == Data::Then {
            let failed = "The older version is in place, but its saved files could not all be put back";
            for file in self.kept(folder)? { fs::remove_file(file).map_err(why(failed))?; }
            for (file, bytes) in kept { fs::write(self.mods().join(file), bytes).map_err(why(failed))?; }
        }
        Ok(())
    }

    /// Takes the mod out. Its saved files stay where they are.
    pub fn remove(&self, folder: &str) -> Result<()> {
        switch::set(&self.mods(), folder, false)?;
        self.back_up(folder)?;
        self.prune(folder);
        Ok(())
    }

    /// Puts `new` in the mod's place and keeps it on or off as it was. A new mod starts on.
    fn swap(&self, folder: &str, new: &Path) -> Result<()> {
        let mods = self.mods();
        let live = mods.join(folder);
        let on = !live.exists() || switch::is_on(&mods, folder);
        let backup = if live.exists() { Some(self.back_up(folder)?) } else { None };
        if let Err(e) = fs::rename(new, &live) {
            if let Some(dir) = backup {
                fs::rename(dir.join("mod"), &live)
                    .map_err(why(format!("The change failed. Your mod is safe in {}", dir.display())))?;
                let _ = fs::remove_dir_all(dir);
            }
            return Err(format!("Could not put the new version in place, so nothing changed: {e}"));
        }
        switch::set(&mods, folder, on)?;
        self.prune(folder);
        Ok(())
    }

    /// Moves the mod's folder into a new backup, with copies of its saved files.
    fn back_up(&self, folder: &str) -> Result<PathBuf> {
        let live = self.mods().join(folder);
        let version = self.marker(folder).map(|m| m.version);
        let at = now();
        let home = self.backups_of(folder);
        let label = version.as_deref().unwrap_or("by-hand");
        let id = (0..).map(|n| format!("{at}-{n}-{label}")).find(|id| !home.join(id).exists()).unwrap();
        let dir = home.join(&id);
        fs::create_dir_all(dir.join("kept")).map_err(why("Could not make a backup"))?;
        let filled = (|| {
            for file in self.kept(folder)? {
                copy(&file, &dir.join("kept").join(file.file_name().unwrap()))?;
            }
            write_json(&dir.join("info.json"), &Backup { id, version, at })?;
            fs::rename(&live, dir.join("mod"))
                .map_err(why("Could not move the mod's folder. Close Icarus and any window that shows the folder"))
        })();
        if let Err(e) = filled {
            let _ = fs::remove_dir_all(&dir);
            return Err(e);
        }
        Ok(dir)
    }

    /// Copies installed by hand are never dropped, because they can't be downloaded again.
    fn prune(&self, folder: &str) {
        for old in self.backups(folder).into_iter().filter(|b| b.version.is_some()).skip(KEEP_BACKUPS) {
            let _ = fs::remove_dir_all(self.backups_of(folder).join(old.id));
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

/// A mod's zip holds its folder, and may have files such as LICENSE beside it, which are skipped.
fn unpack(zip: &[u8], folder: &str, to: &Path) -> Result<BTreeSet<String>> {
    let mut files = BTreeSet::new();
    unpack_with(zip, |path| {
        let parts: Vec<String> = path.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
        if parts.len() == 1 { return Ok(None); }
        if parts[0] != folder { return Err(format!("The zip holds more than {folder}, so it was not installed.")); }
        files.insert(parts[1..].join("/"));
        Ok(Some(to.join(path)))
    })?;
    if !files.contains("Scripts/main.lua") { return Err(format!("The zip doesn't hold {folder}.")); }
    files.remove(FLAG);
    Ok(files)
}
