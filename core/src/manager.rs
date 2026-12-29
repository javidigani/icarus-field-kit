//! What the window shows and does.
use crate::{
    catalog::{self, ModInfo},
    game, own, install::{self, now, Backup, Data, Place},
    releases::{version, Release, Source},
    switch, why, Result,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::{Path, PathBuf}};

pub const OWN_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const UE4SS_VERSION: &str = "4.0.0";
const UE4SS_URL: &str = "https://github.com/UE4SS-RE/RE-UE4SS/releases/download/v4.0.0/UE4SS_v4.0.0.zip";
const UE4SS_SHA256: &str = "251ad0d1381a241750e036f5918cbf2b5d7ec58ebc608cb2dd09d459d0c81e45";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    /// Only a folder that the player confirmed.
    #[serde(rename = "confirmed")]
    icarus: Option<PathBuf>,
    /// The version whose welcome or release notes the player has closed.
    seen: Option<String>,
    auto: bool,
    mods: BTreeMap<String, Choice>,
    checked: BTreeMap<String, Checked>,
    /// When GitHub last answered for every mod.
    checked_at: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Choice {
    /// None follows the setting for all mods.
    auto: Option<bool>,
    /// The player went back to an older version, so it is not updated by itself.
    held: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Checked { releases: Vec<Release> }

#[derive(Serialize)]
pub struct View {
    pub icarus: Option<PathBuf>,
    /// The first time: show the welcome.
    pub welcome: bool,
    /// The first time after an update: this version's release notes.
    pub news: Option<&'static str>,
    /// Until a folder is confirmed: where Icarus seems to be.
    pub found: Vec<PathBuf>,
    pub own_version: &'static str,
    /// The manager's newest version, if the last check found out. None: not checked, or it failed.
    pub own_newest: Option<String>,
    pub own_update: bool,
    pub groups: &'static [catalog::Group],
    pub ue4ss: bool,
    pub ue4ss_version: &'static str,
    pub running: bool,
    pub auto: bool,
    pub checked_at: u64,
    pub test: bool,
    pub mods: Vec<ModView>,
}

#[derive(Serialize)]
pub struct ModView {
    #[serde(flatten)] pub info: ModInfo,
    /// "none", "hand" or "managed"
    pub state: &'static str,
    pub version: Option<String>,
    pub on: bool,
    pub newest: Option<String>,
    pub update: bool,
    /// The update will be installed without asking, once Icarus is closed.
    pub due: bool,
    pub auto: Option<bool>,
    pub held: bool,
    pub releases: Vec<Release>,
    pub backups: Vec<Backup>,
}

pub struct Manager {
    file: PathBuf,
    source: Source,
    saved: Saved,
    running: fn() -> Result<bool>,
    own_newest: Option<String>,
    is_new: bool,
}

/// This version's release notes, without the heading that names the version.
fn notes() -> &'static str {
    let text = include_str!("../../RELEASE_NOTES.md");
    text.split_once('\n').map_or("", |(_, notes)| notes.trim())
}

impl Manager {
    /// home: where the manager keeps its own settings.
    pub fn new(home: &Path, source: Source) -> Self {
        let file = home.join("settings.json");
        let saved = fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let mut me = Self { file, source, saved, running: game::running, own_newest: None, is_new: false };
        // Versions before 1.2.0 didn't keep `seen`, but those players know the manager already.
        me.is_new = me.saved.seen.is_none() && me.saved.icarus.is_none();
        // The player may have moved the game since. Then it is searched and confirmed again.
        if !me.saved.icarus.as_deref().is_some_and(game::is_icarus) { me.saved.icarus = None; }
        me
    }

    pub fn with_running(mut self, running: fn() -> Result<bool>) -> Self { self.running = running; self }

    fn is_test(&self) -> bool { matches!(self.source, Source::Folder(_)) }

    fn save(&self) -> Result<()> {
        let failed = "Could not save the manager's settings";
        fs::create_dir_all(self.file.parent().unwrap()).map_err(why(failed))?;
        let new = self.file.with_extension("json.new");
        fs::write(&new, serde_json::to_string_pretty(&self.saved).map_err(why(failed))?).map_err(why(failed))?;
        fs::rename(&new, &self.file).map_err(why(failed))
    }

    fn search(&self) -> Vec<PathBuf> {
        match &self.source {
            Source::GitHub => game::search(),
            Source::Folder(releases) => releases.parent().map(|kit| kit.join("Icarus"))
                .filter(|p| game::is_icarus(p)).into_iter().collect(),
        }
    }

    /// The player closed the welcome or the release notes.
    pub fn seen(&mut self) -> Result<()> {
        self.is_new = false;
        self.saved.seen = Some(OWN_VERSION.into());
        self.save()
    }

    /// Uses the Icarus folder that the player confirmed or picked.
    pub fn choose(&mut self, folder: &Path) -> Result<()> {
        let chosen = game::from_chosen(folder)
            .ok_or("Icarus is not in that folder. Pick the folder that Steam calls Icarus.")?;
        if self.is_test() && !self.search().contains(&chosen) {
            return Err("This test copy only works on its own pretend Icarus folder.".into());
        }
        self.saved.icarus = Some(chosen);
        if self.is_new { return self.seen(); } // so a new player never gets the notes of an update
        self.save()
    }

    /// Replaces the manager with its newest release, if there is a newer one. `exe` is the running
    /// program. Returns the new version, which runs once the program is started again.
    pub fn update_self(&self, exe: &Path) -> Result<Option<String>> {
        // No answer from GitHub is not worth a warning here: checking the mods will tell.
        let Ok(releases) = self.source.list(catalog::OWN_REPO, catalog::OWN_ZIP) else { return Ok(None) };
        let Some(newest) = releases.iter().find(|r| !r.prerelease) else { return Ok(None) };
        if version(&newest.version) <= version(OWN_VERSION) { return Ok(None); }
        let zip = self.source.download(&newest.url, &newest.sha256)?;
        own::replace(exe, &zip)?;
        Ok(Some(newest.version.clone()))
    }

    fn win64(&self) -> Result<PathBuf> {
        Ok(game::win64(self.saved.icarus.as_deref().ok_or("Confirm your Icarus folder first.")?))
    }

    fn place(&self) -> Result<Place> {
        let ue4ss = self.win64()?.join("ue4ss");
        if !ue4ss.join("Mods").is_dir() { return Err("UE4SS is not installed yet.".into()); }
        Ok(Place { ue4ss })
    }

    /// The Mods folder, when it is safe to change files in it.
    fn to_change(&self, folder: &str) -> Result<(Place, &'static ModInfo)> {
        let info = catalog::find(folder).ok_or("That is not one of our mods.")?;
        self.closed()?;
        Ok((self.place()?, info))
    }

    fn closed(&self) -> Result<()> {
        if (self.running)()? { return Err("Close Icarus first. Mods can't be changed while it runs.".into()); }
        Ok(())
    }

    pub fn view(&self) -> View {
        let place = self.place().ok();
        View {
            icarus: self.saved.icarus.clone(),
            welcome: self.is_new,
            news: (!self.is_new && self.saved.seen.as_deref().and_then(version) < version(OWN_VERSION)).then(notes),
            found: if self.saved.icarus.is_none() { self.search() } else { Vec::new() },
            own_version: OWN_VERSION,
            own_update: self.own_newest.as_deref().is_some_and(|new| version(new) > version(OWN_VERSION)),
            own_newest: self.own_newest.clone(),
            groups: catalog::GROUPS,
            ue4ss: place.is_some(),
            ue4ss_version: UE4SS_VERSION,
            running: (self.running)().unwrap_or(false),
            auto: self.saved.auto,
            checked_at: self.saved.checked_at,
            test: self.is_test(),
            mods: catalog::MODS.iter().map(|m| self.view_mod(m, place.as_ref())).collect(),
        }
    }

    fn view_mod(&self, info: &ModInfo, place: Option<&Place>) -> ModView {
        let choice = self.saved.mods.get(info.folder).cloned().unwrap_or_default();
        let checked = self.saved.checked.get(info.folder).cloned().unwrap_or_default();
        let folder = place.and_then(|p| p.folder(info));
        let there = folder.is_some();
        let marker = place.zip(folder).and_then(|(p, f)| p.marker(f));
        let newest = checked.releases.iter().find(|r| !r.prerelease).map(|r| r.version.clone());
        let current = marker.map(|m| m.version);
        let update = there && match (&current, &newest) {
            (Some(have), Some(new)) => version(new) > version(have),
            (None, Some(_)) => true,
            _ => false,
        };
        ModView {
            info: info.clone(),
            state: if !there { "none" } else if current.is_some() { "managed" } else { "hand" },
            version: current.filter(|_| there),
            on: place.zip(folder).is_some_and(|(p, f)| switch::is_on(&p.mods(), f)),
            due: update && !choice.held && choice.auto.unwrap_or(self.saved.auto),
            newest, update,
            auto: choice.auto,
            held: choice.held,
            releases: checked.releases,
            backups: place.map(|p| p.backups(info)).unwrap_or_default(),
        }
    }

    /// Asks GitHub for each mod's releases. A mod without any is a normal answer. When GitHub can't
    /// be asked, that is so for every mod: the last known releases and the last time stay.
    pub fn check(&mut self) -> Result<()> {
        self.own_newest = None;
        let failed = |e| format!("Could not check for updates. {e}");
        for info in catalog::MODS {
            let releases = self.source.list(info.repo, info.folder).map_err(failed)?;
            self.saved.checked.insert(info.folder.into(), Checked { releases });
        }
        let own = self.source.list(catalog::OWN_REPO, catalog::OWN_ZIP).map_err(failed)?;
        self.own_newest = Some(own.into_iter().find(|r| !r.prerelease).map_or(OWN_VERSION.into(), |r| r.version));
        self.saved.checked_at = now();
        self.save()
    }

    /// Installs a version, or updates to it. None: the newest.
    pub fn install(&mut self, folder: &str, wanted: Option<&str>) -> Result<()> {
        self.to_change(folder)?;
        self.fetch(folder, wanted, true)
    }

    fn fetch(&mut self, folder: &str, wanted: Option<&str>, only_closed: bool) -> Result<()> {
        let info = catalog::find(folder).ok_or("That is not one of our mods.")?;
        let place = self.place()?;
        let checked = self.saved.checked.get(folder).cloned().unwrap_or_default();
        let newest = checked.releases.iter().find(|r| !r.prerelease);
        let release = match wanted {
            Some(v) => checked.releases.iter().find(|r| r.version == v),
            None => newest,
        }.ok_or_else(|| format!("{} has no release to install yet.", info.name))?;
        let zip = self.source.download(&release.url, &release.sha256)?;
        if only_closed { self.closed()?; } // the game may have been started during the download
        place.install(info, &release.version, &zip)?;
        let older = newest.is_some_and(|n| version(&n.version) > version(&release.version));
        self.saved.mods.entry(folder.into()).or_default().held = older;
        self.save()
    }

    pub fn go_back(&mut self, folder: &str, id: &str, data: Data) -> Result<()> {
        let (place, info) = self.to_change(folder)?;
        place.go_back(info, id, data)?;
        self.saved.mods.entry(folder.into()).or_default().held = true;
        self.save()
    }

    /// Turning on a mod that isn't there yet installs its newest version. This works while Icarus
    /// runs, because UE4SS only looks for mods when the game starts: the change waits for a restart.
    pub fn set_on(&mut self, folder: &str, on: bool) -> Result<()> {
        let info = catalog::find(folder).ok_or("That is not one of our mods.")?;
        let place = self.place()?;
        match place.folder(info) {
            Some(there) => switch::set(&place.mods(), there, on),
            None if on => self.fetch(folder, None, false),
            None => Ok(()),
        }
    }

    pub fn set_auto_all(&mut self, auto: bool) -> Result<()> { self.saved.auto = auto; self.save() }

    pub fn set_auto(&mut self, folder: &str, auto: Option<bool>) -> Result<()> {
        catalog::find(folder).ok_or("That is not one of our mods.")?;
        let choice = self.saved.mods.entry(folder.into()).or_default();
        choice.auto = auto;
        choice.held = false;
        self.save()
    }

    /// Updates every mod that is set to update by itself, copies installed by hand included: those
    /// stay as a backup. Not the mods that the player went back on. Returns names and problems.
    pub fn auto_update(&mut self) -> (Vec<String>, Vec<String>) {
        let due: Vec<ModView> = self.view().mods.into_iter().filter(|m| m.due).collect();
        let (mut done, mut failed) = (Vec::new(), Vec::new());
        for m in due {
            match self.install(m.info.folder, None) {
                Ok(()) => done.push(m.info.name.to_string()),
                Err(e) => failed.push(format!("{}: {e}", m.info.name)),
            }
        }
        (done, failed)
    }

    pub fn install_ue4ss(&mut self) -> Result<()> {
        let win64 = self.win64()?;
        self.closed()?;
        if install::has_ue4ss(&win64) {
            return Err("There is already a UE4SS or another mod loader here, so nothing was changed.".into());
        }
        let zip = match &self.source {
            Source::GitHub => self.source.download(UE4SS_URL, UE4SS_SHA256)?,
            Source::Folder(_) => self.source.download("UE4SS_v4.0.0.zip", UE4SS_SHA256)?,
        };
        install::install_ue4ss(&win64, &zip)
    }
}
