//! What the window shows and does.
use crate::{
    catalog::{self, ModInfo},
    game, own, install::{self, now, Place},
    releases::{is_test, usable, version, Release, Source, VersionList},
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
    /// Show test versions of the mods and the manager, and the experimental mods. They are only ever
    /// installed when the player picks one.
    tests: bool,
    mods: BTreeMap<String, Choice>,
    checked: BTreeMap<String, Checked>,
    /// The manager's own releases.
    own: Vec<Release>,
    /// When GitHub last answered for every mod.
    checked_at: u64,
    /// The version that tried to move to its new name with the setup file.
    moved: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Choice {
    /// None follows the setting for all mods.
    auto: Option<bool>,
    /// Test versions of this mod. None follows the setting for all mods.
    tests: Option<bool>,
    /// The player went back to an older version, so it is not updated by itself until a release
    /// comes out that is newer than `passed`, the newest one at that time.
    held: bool,
    passed: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Checked { releases: Vec<Release> }

#[derive(Serialize)]
pub struct GroupView { pub name: &'static str, pub together: &'static str, pub folders: Vec<&'static str> }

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
    /// A test version of the manager that is newer than this one and the published one.
    pub own_test: Option<String>,
    /// While this is a test version: the published one to go back to.
    pub own_back: Option<String>,
    pub own_releases: Vec<Release>,
    pub groups: Vec<GroupView>,
    pub ue4ss: bool,
    pub ue4ss_version: &'static str,
    pub running: bool,
    pub auto: bool,
    pub tests: bool,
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
    /// A test version that is newer than both the installed and the published one.
    pub test_ready: Option<String>,
    /// The installed version is one for testers.
    pub testing: bool,
    /// Not one of the standard mods yet: it has no version 1.0.0 or later.
    pub experimental: bool,
    /// The update will be installed without asking, once Icarus is closed.
    pub due: bool,
    pub auto: Option<bool>,
    pub tests: Option<bool>,
    pub held: bool,
    /// The ones on offer: published, the installed one, and test versions if the player wants to see those.
    pub releases: Vec<Release>,
}

pub struct Manager {
    file: PathBuf,
    source: Source,
    saved: Saved,
    running: fn() -> Result<bool>,
    own_checked: bool,
    is_new: bool,
    /// The version list was asked for. That happens once each time the app is opened.
    opened: bool,
    /// The version list, until the first check has used it. Later checks ask for each repo.
    listed: Option<VersionList>,
}

const EXPERIMENTS: (&str, &str) = ("Experiments", "New mods we are still trying out. They only show together with test versions, and only update when you press Update.");

fn testing(v: &str) -> bool { version(v).is_some_and(|v| is_test(&v)) }

fn on_offer(releases: &[Release], tests: bool) -> impl Iterator<Item = &Release> {
    releases.iter().filter(move |r| tests || !r.prerelease)
}

/// The version to install or update to: the newest published one. Only a mod that has none, such as an
/// experimental one, offers a test version here, and preferably one like 0.2.0 over 0.3.0-test.1.
fn newest<'a>(releases: &[&'a Release]) -> Option<&'a Release> {
    releases.iter().find(|r| !r.prerelease)
        .or_else(|| releases.iter().find(|r| !r.version.contains('-')))
        .or(releases.first()).copied()
}

fn newer(a: &str, b: &str) -> bool { version(a) > version(b) }

/// This version's release notes, without the heading that names the version.
fn notes() -> &'static str {
    let text = include_str!("../../RELEASE_NOTES.md");
    text.split_once('\n').map_or("", |(_, notes)| notes.trim())
}

/// The first time under a new name: takes over the settings from the folder of the earlier one.
pub fn take_over(home: &Path, old: &Path) {
    let file = home.join("settings.json");
    if file.exists() || !old.join("settings.json").is_file() { return; }
    let _ = fs::create_dir_all(home);
    let _ = fs::copy(old.join("settings.json"), file);
}

impl Manager {
    /// home: where the manager keeps its own settings.
    pub fn new(home: &Path, source: Source) -> Self {
        let file = home.join("settings.json");
        let saved = fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let mut me = Self { file, source, saved, running: game::running, own_checked: false, is_new: false, opened: false, listed: None };
        // Versions before 1.2.0 didn't keep `seen`, but those players know the manager already.
        me.is_new = me.saved.seen.is_none() && me.saved.icarus.is_none();
        // Versions before 1.6.0 knew the mods under their earlier names.
        for info in catalog::MODS {
            for old in info.old_folders {
                if let Some(choice) = me.saved.mods.remove(*old) { me.saved.mods.entry(info.folder.into()).or_insert(choice); }
                if let Some(checked) = me.saved.checked.remove(*old) { me.saved.checked.entry(info.folder.into()).or_insert(checked); }
            }
        }
        // Versions before 1.5.1 didn't keep `passed`.
        for (folder, choice) in me.saved.mods.iter_mut().filter(|(_, c)| c.held && c.passed.is_none()) {
            choice.passed = me.saved.checked.get(folder).and_then(|c| on_offer(&c.releases, false).next()).map(|r| r.version.clone());
        }
        // The player may have moved the game since. Then it is searched and confirmed again.
        if !me.saved.icarus.as_deref().is_some_and(game::is_icarus) { me.saved.icarus = None; }
        me
    }

    pub fn with_running(mut self, running: fn() -> Result<bool>) -> Self { self.running = running; self }

    /// This start is the end of an update, so the opening was counted already.
    pub fn after_update(mut self, updated: bool) -> Self { self.opened = updated; self }

    fn open_list(&mut self) {
        if !std::mem::replace(&mut self.opened, true) { self.listed = self.source.version_list(); }
    }

    fn list(&self, repo: &str, names: &[&str], ending: &str) -> Result<Vec<Release>> {
        match self.listed.as_ref().and_then(|l| l.get(repo)) {
            Some(releases) => Ok(usable(releases, names, ending)),
            None => self.source.list(repo, names, ending),
        }
    }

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

    /// Replaces the manager with its newest published release, if that is newer, or with the version
    /// that the player picked. `exe` is the running program. Returns the new version, which runs once the program is started again.
    pub fn update_self(&mut self, exe: &Path, wanted: Option<&str>) -> Result<Option<String>> {
        self.open_list();
        // No answer from GitHub is not worth a warning here: checking the mods will tell.
        let Ok(releases) = self.list_own(".zip") else { return Ok(None) };
        let release = match wanted {
            Some(v) => Some(on_offer(&releases, self.saved.tests).find(|r| r.version == v).ok_or("That version can't be found any more.")?),
            None => on_offer(&releases, false).next().filter(|r| newer(&r.version, OWN_VERSION)),
        };
        let Some(release) = release else { return Ok(None) };
        let zip = self.source.download(&release.url, &release.sha256)?;
        own::replace(exe, &zip)?;
        Ok(Some(release.version.clone()))
    }

    fn list_own(&self, ending: &str) -> Result<Vec<Release>> {
        self.list(catalog::OWN_REPO, &[catalog::OWN_ZIP, catalog::OLD_OWN_ZIP], ending)
    }

    /// For a copy that was installed under the manager's earlier name: downloads this version's setup
    /// file, which moves it to the new name. Each version tries that once, so a setup file that
    /// doesn't work can't keep the manager from opening.
    pub fn setup_file(&mut self) -> Result<Option<PathBuf>> {
        if self.saved.moved.as_deref() == Some(OWN_VERSION) { return Ok(None); }
        let Some(release) = self.list_own(".exe")?.into_iter().find(|r| r.version == OWN_VERSION) else { return Ok(None) };
        let setup = self.source.download(&release.url, &release.sha256)?;
        self.saved.moved = Some(OWN_VERSION.into());
        self.save()?;
        let file = self.file.with_file_name("IcarusFieldKit-Setup.exe");
        fs::write(&file, setup).map_err(why("Could not write the setup file"))?;
        Ok(Some(file))
    }

    /// The manager's newest published version. None: the last check didn't find out.
    fn own_newest(&self) -> Option<String> {
        self.own_checked.then(|| on_offer(&self.saved.own, false).next().map_or(OWN_VERSION.into(), |r| r.version.clone()))
    }

    fn win64(&self) -> Result<PathBuf> {
        Ok(game::win64(self.saved.icarus.as_deref().ok_or("Confirm your Icarus folder first.")?))
    }

    fn place(&self) -> Result<Place> {
        let ue4ss = self.win64()?.join("ue4ss");
        if !ue4ss.join("Mods").is_dir() { return Err("UE4SS is not installed yet.".into()); }
        Ok(Place::open(ue4ss))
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
        let own_newest = self.own_newest();
        let published = on_offer(&self.saved.own, false).next().map(|r| r.version.clone());
        let mods: Vec<ModView> = catalog::MODS.iter().map(|m| self.view_mod(m, place.as_ref()))
            .filter(|m| self.saved.tests || !m.experimental).collect();
        let pick = |folders: &[&'static str], experimental| folders.iter().copied()
            .filter(|f| mods.iter().any(|m| m.info.folder == *f && m.experimental == experimental)).collect::<Vec<_>>();
        let mut groups: Vec<GroupView> = catalog::GROUPS.iter()
            .map(|g| GroupView { name: g.name, together: g.together, folders: pick(g.folders, false) }).collect();
        let all: Vec<_> = catalog::MODS.iter().map(|m| m.folder).collect();
        groups.push(GroupView { name: EXPERIMENTS.0, together: EXPERIMENTS.1, folders: pick(&all, true) });
        groups.retain(|g| !g.folders.is_empty());
        View {
            icarus: self.saved.icarus.clone(),
            welcome: self.is_new,
            news: (!self.is_new && self.saved.seen.as_deref().and_then(version) < version(OWN_VERSION)).then(notes),
            found: if self.saved.icarus.is_none() { self.search() } else { Vec::new() },
            own_version: OWN_VERSION,
            own_update: own_newest.as_deref().is_some_and(|new| newer(new, OWN_VERSION)),
            own_test: self.saved.own.iter().find(|r| self.saved.tests && r.prerelease).map(|r| r.version.clone())
                .filter(|v| newer(v, OWN_VERSION) && published.as_deref().is_none_or(|p| newer(v, p))),
            own_back: published.filter(|p| testing(OWN_VERSION) && newer(OWN_VERSION, p)),
            own_newest,
            own_releases: self.saved.own.iter().filter(|r| self.saved.tests || !r.prerelease || r.version == OWN_VERSION).cloned().collect(),
            groups,
            ue4ss: place.is_some(),
            ue4ss_version: UE4SS_VERSION,
            running: (self.running)().unwrap_or(false),
            auto: self.saved.auto,
            tests: self.saved.tests,
            checked_at: self.saved.checked_at,
            test: self.is_test(),
            mods,
        }
    }

    fn view_mod(&self, info: &ModInfo, place: Option<&Place>) -> ModView {
        let choice = self.saved.mods.get(info.folder).cloned().unwrap_or_default();
        let checked = self.saved.checked.get(info.folder).cloned().unwrap_or_default();
        let folder = place.and_then(|p| p.folder(info));
        let there = folder.is_some();
        let marker = place.zip(folder).and_then(|(p, f)| p.marker(f));
        let experimental = !checked.releases.is_empty() && checked.releases.iter().all(|r| r.version.starts_with("0."));
        let tests = self.tests(info.folder);
        let current = marker.map(|m| m.version);
        let releases: Vec<&Release> = checked.releases.iter()
            .filter(|r| tests || !r.prerelease || there && current.as_deref() == Some(&r.version)).collect();
        let best = newest(&releases);
        let newest = best.map(|r| r.version.clone());
        let update = there && match (&current, &newest) {
            (Some(have), Some(new)) => newer(new, have),
            (None, Some(_)) => true,
            _ => false,
        };
        let held = choice.held && !choice.passed.as_deref().zip(newest.as_deref()).is_some_and(|(passed, new)| newer(new, passed));
        let test_ready = releases.iter().find(|r| r.prerelease).map(|r| r.version.clone())
            .filter(|v| there && [&current, &newest].into_iter().flatten().all(|other| newer(v, other)));
        ModView {
            info: info.clone(),
            state: if !there { "none" } else if current.is_some() { "managed" } else { "hand" },
            testing: there && current.as_deref().is_some_and(testing),
            version: current.filter(|_| there),
            on: place.zip(folder).is_some_and(|(p, f)| switch::is_on(&p.mods(), f)),
            // A test version is only installed when the player asks for it.
            due: update && !held && best.is_some_and(|r| !r.prerelease) && choice.auto.unwrap_or(self.saved.auto),
            newest, update, test_ready, experimental,
            auto: choice.auto,
            tests: choice.tests,
            held,
            releases: releases.into_iter().cloned().collect(),
        }
    }

    /// Asks GitHub for each mod's releases. A mod without any is a normal answer. When GitHub can't
    /// be asked, that is so for every mod: the last known releases and the last time stay.
    pub fn check(&mut self) -> Result<()> {
        self.open_list();
        let result = self.check_all();
        self.listed = None;
        result
    }

    fn check_all(&mut self) -> Result<()> {
        self.own_checked = false;
        let failed = |e| format!("Could not check for updates. {e}");
        for info in catalog::MODS {
            let releases = self.list(info.repo, &info.names(), ".zip").map_err(failed)?;
            self.saved.checked.insert(info.folder.into(), Checked { releases });
        }
        let own = self.list_own(".zip").map_err(failed)?;
        self.saved.own = own;
        self.own_checked = true;
        self.saved.checked_at = now();
        self.save()
    }

    /// Installs a version, or updates to it. None: the newest published one.
    pub fn install(&mut self, folder: &str, wanted: Option<&str>) -> Result<()> {
        self.to_change(folder)?;
        self.fetch(folder, wanted, true)
    }

    fn fetch(&mut self, folder: &str, wanted: Option<&str>, only_closed: bool) -> Result<()> {
        let info = catalog::find(folder).ok_or("That is not one of our mods.")?;
        let place = self.place()?;
        let checked = self.saved.checked.get(folder).cloned().unwrap_or_default();
        let releases: Vec<&Release> = on_offer(&checked.releases, self.tests(folder)).collect();
        let newest = newest(&releases);
        let release = match wanted {
            Some(v) => releases.iter().copied().find(|r| r.version == v),
            None => newest,
        }.ok_or_else(|| format!("{} has no release to install yet.", info.name))?;
        let zip = self.source.download(&release.url, &release.sha256)?;
        if only_closed { self.closed()?; } // the game may have been started during the download
        place.install(info, &release.version, &zip)?;
        let passed = newest.filter(|n| newer(&n.version, &release.version)).map(|n| n.version.clone());
        let choice = self.saved.mods.entry(folder.into()).or_default();
        choice.held = passed.is_some();
        choice.passed = passed;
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

    fn tests(&self, folder: &str) -> bool {
        self.saved.mods.get(folder).and_then(|c| c.tests).unwrap_or(self.saved.tests)
    }

    /// Without test versions there are no experimental mods, so those are turned off.
    pub fn set_tests_all(&mut self, tests: bool) -> Result<()> {
        if !tests {
            let on: Vec<_> = self.view().mods.into_iter().filter(|m| m.experimental && m.on).map(|m| m.info.folder).collect();
            for folder in on { self.set_on(folder, false)?; }
        }
        self.saved.tests = tests;
        self.save()
    }

    pub fn set_tests(&mut self, folder: &str, tests: Option<bool>) -> Result<()> {
        catalog::find(folder).ok_or("That is not one of our mods.")?;
        self.saved.mods.entry(folder.into()).or_default().tests = tests;
        self.save()
    }

    pub fn set_auto(&mut self, folder: &str, auto: Option<bool>) -> Result<()> {
        catalog::find(folder).ok_or("That is not one of our mods.")?;
        let choice = self.saved.mods.entry(folder.into()).or_default();
        choice.auto = auto;
        choice.held = false;
        choice.passed = None;
        self.save()
    }

    /// Updates every mod that is set to update by itself, copies installed by hand included: those
    /// stay as a backup. Not the mods that the player went
    /// back on, until something newer comes out, and never to a test version. Returns names and problems.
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
