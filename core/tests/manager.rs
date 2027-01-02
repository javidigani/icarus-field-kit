use manager_core::{catalog, game, install::{Backup, Place}, manager::{take_over, Manager}, releases::{parse, Source}, switch};
use sha2::{Digest, Sha256};
use std::{fs, io::Write, path::{Path, PathBuf}, sync::atomic::{AtomicU32, Ordering}};

const BOX: &str = "IcarusFieldKit_BoxSorting";
static N: AtomicU32 = AtomicU32::new(0);

fn zip(files: &[(&str, &str)]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, text) in files {
        z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(text.as_bytes()).unwrap();
    }
    z.finish().unwrap().into_inner()
}

struct World { root: PathBuf, releases: Vec<String> }

impl World {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!("imm-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("releases")).unwrap();
        fs::create_dir_all(root.join("Icarus/Icarus/Binaries/Win64/ue4ss/Mods")).unwrap();
        fs::write(root.join("Icarus/Icarus/Binaries/Win64/Icarus-Win64-Shipping.exe"), "").unwrap();
        World { root, releases: vec![] }
    }
    fn mods(&self) -> PathBuf { self.root.join("Icarus/Icarus/Binaries/Win64/ue4ss/Mods") }
    fn read(&self, file: &str) -> String { fs::read_to_string(self.mods().join(file)).unwrap() }
    fn write(&self, file: &str, text: &str) {
        let path = self.mods().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    fn release_zip(&mut self, v: &str, bytes: Vec<u8>, sha: Option<String>) { self.release_file(BOX, v, bytes, sha) }
    fn release_file(&mut self, folder: &str, v: &str, bytes: Vec<u8>, sha: Option<String>) {
        let name = format!("{folder}-{v}.zip");
        let sha = sha.unwrap_or_else(|| Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect());
        fs::write(self.root.join("releases").join(&name), bytes).unwrap();
        self.releases.push(format!(r#"{{"tag_name":"{v}","published_at":"2026-12-29T00:00:00Z","body":"n","assets":[{{"name":"{name}","browser_download_url":"{name}","digest":"sha256:{sha}"}}]}}"#));
        fs::write(self.root.join("releases/icarus-field-kit-box-sorting.json"), format!("[{}]", self.releases.join(","))).unwrap();
    }
    fn release(&mut self, v: &str) { self.release_as(BOX, v); }
    /// As from before or after the mod was renamed.
    fn release_as(&mut self, folder: &str, v: &str) {
        let main = format!("code {v}");
        let own = format!("{folder}/Scripts/only_{v}.lua");
        let bytes = zip(&[("LICENSE", "x"), (&format!("{folder}/Scripts/main.lua"), &main), (&own, ""), (&format!("{folder}/enabled.txt"), "")]);
        self.release_file(folder, v, bytes, None);
    }
    fn manager(&self) -> Manager {
        let mut m = Manager::new(&self.root.join("home"), Source::Folder(self.root.join("releases"))).with_running(|| Ok(false));
        m.choose(&self.root.join("Icarus")).unwrap();
        m.check().unwrap();
        m
    }
}
impl Drop for World { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.root); } }

fn the_box(m: &Manager) -> manager_core::manager::ModView {
    m.view().mods.into_iter().find(|x| x.info.folder == BOX).unwrap()
}

/// The copies the manager keeps out of sight.
fn backups(w: &World) -> Vec<Backup> {
    Place { ue4ss: w.mods().parent().unwrap().into() }.backups(catalog::find(BOX).unwrap())
}

#[test]
fn installs_updates_and_keeps_saved_files() {
    let mut w = World::new();
    w.release("v1.1.0");
    let mut m = w.manager();
    m.install(BOX, None).unwrap();
    let v = the_box(&m);
    assert_eq!((v.state, v.version.as_deref(), v.on, v.update), ("managed", Some("1.1.0"), true, false));
    w.write(&format!("{BOX}_boxes_A.txt"), "labels");
    w.write(&format!("{BOX}/in_folder.txt"), "mine");
    w.release("v1.2.0");
    m.check().unwrap();
    assert!(the_box(&m).update);
    m.install(BOX, None).unwrap();
    assert_eq!(w.read(&format!("{BOX}/Scripts/main.lua")), "code v1.2.0");
    assert!(!w.mods().join(BOX).join("Scripts/only_v0.1.0.lua").exists());
    assert_eq!(w.read(&format!("{BOX}/in_folder.txt")), "mine");
    assert_eq!(w.read(&format!("{BOX}_boxes_A.txt")), "labels");
}

#[test]
fn going_back_keeps_saved_files_and_stays() {
    let mut w = World::new();
    w.release("v1.1.0");
    w.release("v1.2.0");
    let mut m = w.manager();
    m.install(BOX, None).unwrap();
    w.write(&format!("{BOX}_boxes_A.txt"), "labels");
    m.install(BOX, Some("1.1.0")).unwrap();
    assert_eq!(w.read(&format!("{BOX}/Scripts/main.lua")), "code v1.1.0");
    assert_eq!(w.read(&format!("{BOX}_boxes_A.txt")), "labels");
    let v = the_box(&m);
    assert!(v.held && v.update && v.version.as_deref() == Some("1.1.0"));
    // Held: not updated by itself, even with updates on.
    m.set_auto_all(true).unwrap();
    assert!(m.auto_update().0.is_empty());
    m.set_auto(BOX, None).unwrap();
    assert_eq!(m.auto_update().0, ["Box Sorting"]);
}

#[test]
fn takes_over_a_copy_installed_by_hand() {
    let mut w = World::new();
    w.write(&format!("{BOX}/Scripts/main.lua"), "by hand");
    w.write(&format!("{BOX}/Scripts/config.lua"), "my settings");
    w.write(&format!("{BOX}/boxes_A.txt"), "labels");
    w.write(&format!("{BOX}/enabled.txt"), "");
    w.release("v1.1.0");
    let mut m = w.manager();
    assert_eq!(the_box(&m).state, "hand");
    assert!(m.auto_update().0.is_empty(), "never replaced while updates are off");
    // While Icarus runs, the update waits, and nothing is reported as a problem.
    let on = serde_json::json!({ "auto": true });
    m = m.with_running(|| Ok(true));
    let v = m.call("set_auto_all", &on).unwrap();
    assert!(v["problems"].as_array().unwrap().is_empty() && the_box(&m).due && the_box(&m).state == "hand");
    m = m.with_running(|| Ok(false));
    let v = m.call("look_again", &on).unwrap();
    assert!(v["note"].as_str().unwrap().starts_with("Updated Box Sorting."));
    assert_eq!(w.read(&format!("{BOX}/Scripts/main.lua")), "code v1.1.0");
    assert_eq!(w.read(&format!("{BOX}/Scripts/config.lua")), "my settings");
    assert_eq!(w.read(&format!("{BOX}/boxes_A.txt")), "labels");
    let hand = &backups(&w)[0];
    assert_eq!(hand.version, None);
    let kept = format!("../IcarusFieldKit/backups/{BOX}/{}/mod/Scripts/main.lua", hand.id);
    assert_eq!(w.read(&kept), "by hand");
}

#[test]
fn off_clears_both_switches_and_survives_an_update() {
    let mut w = World::new();
    let list = "Other : 1\r\nIcarusFieldKit_BoxSorting : 1\r\n\r\n; Built-in keybinds, do not move up!\r\nKeybinds : 1\r\n";
    w.write("mods.txt", list);
    w.release("v1.1.0");
    let mut m = w.manager();
    m.install(BOX, None).unwrap();
    m.set_on(BOX, false).unwrap();
    assert!(!switch::is_on(&w.mods(), BOX));
    assert_eq!(w.read("mods.txt"), list.replace("IcarusFieldKit_BoxSorting : 1", "IcarusFieldKit_BoxSorting : 0"));
    w.release("v1.2.0");
    m.check().unwrap();
    m.install(BOX, None).unwrap();
    assert!(!the_box(&m).on);
    m.set_on(BOX, true).unwrap();
    assert_eq!(w.read("mods.txt"), list);
}

#[test]
fn refuses_bad_zips_and_a_running_game() {
    let mut w = World::new();
    w.release("v1.1.0");
    let mut m = w.manager();
    m.install(BOX, None).unwrap();
    let main = format!("{BOX}/Scripts/main.lua");
    w.release_zip("v1.2.0", zip(&[(&main, "x")]), Some("0".repeat(64)));
    w.release_zip("v1.3.0", zip(&[(&main, "x"), ("IcarusFieldKit_BoxSorting/../../evil.lua", "x")]), None);
    w.release_zip("v1.4.0", zip(&[(&main, "x"), ("Other/Scripts/main.lua", "x")]), None);
    m.check().unwrap();
    for v in ["1.2.0", "1.3.0", "1.4.0"] {
        assert!(m.install(BOX, Some(v)).is_err(), "{v}");
        assert_eq!(w.read(&main), "code v1.1.0");
    }
    for running in [(|| Ok(true)) as fn() -> manager_core::Result<bool>, || Err("unknown".into())] {
        let mut m = w.manager().with_running(running);
        assert!(m.install(BOX, Some("1.1.0")).is_err());
    }
}

#[test]
fn turning_a_mod_on_installs_it_once() {
    let mut w = World::new();
    let mut m = w.manager();
    assert!(m.set_on(BOX, true).is_err()); // no release yet
    w.release("v1.1.0");
    m.check().unwrap();
    m.set_on(BOX, true).unwrap();
    m.set_on(BOX, false).unwrap();
    assert!(!the_box(&m).on);
    w.write(&format!("{BOX}/in_folder.txt"), "mine");
    m.set_on(BOX, true).unwrap();
    let v = the_box(&m);
    assert_eq!((v.on, v.version.as_deref(), backups(&w).len()), (true, Some("1.1.0"), 0));
    assert_eq!(w.read(&format!("{BOX}/in_folder.txt")), "mine");
}

#[test]
fn keeps_five_backups_and_every_hand_copy() {
    let mut w = World::new();
    w.write(&format!("{BOX}/Scripts/main.lua"), "by hand");
    w.release("v1.1.0");
    let mut m = w.manager();
    for _ in 0..9 { m.install(BOX, None).unwrap(); }
    let b = backups(&w);
    assert_eq!(b.len(), 6);
    assert_eq!(b.iter().filter(|b| b.version.is_none()).count(), 1);
}

#[test]
fn reads_github_releases() {
    let json = r#"[{"tag_name":"v0.9.0","assets":[{"name":"IcarusFieldKit_BoxSorting-v0.9.0.zip","browser_download_url":"u","digest":"sha256:AB"}]},
      {"tag_name":"v0.10.0","body":null,"assets":[{"name":"IcarusFieldKit_BoxSorting-v0.10.0.zip","browser_download_url":"u","digest":"sha256:cd"}]},
      {"tag_name":"v0.11.0","draft":true,"assets":[]},{"tag_name":"v0.12.0","assets":[{"name":"IcarusFieldKit_BoxSorting.zip","browser_download_url":"u","digest":null}]}]"#;
    let v: Vec<_> = parse(json, &[BOX], ".zip").unwrap().into_iter().map(|r| r.version).collect();
    assert_eq!(v, ["0.10.0", "0.9.0"]);
}

#[test]
fn finds_icarus_through_steam() {
    let w = World::new();
    let lib = w.root.join("lib");
    fs::create_dir_all(lib.join("steamapps/common/Icarus/Icarus/Binaries/Win64")).unwrap();
    fs::write(lib.join("steamapps/common/Icarus/Icarus/Binaries/Win64/Icarus-Win64-Shipping.exe"), "").unwrap();
    let steam = w.root.join("steam");
    fs::create_dir_all(steam.join("steamapps")).unwrap();
    fs::write(steam.join("steamapps/libraryfolders.vdf"), format!("\"libraryfolders\"\n{{\n \"0\"\n {{\n  \"path\"\t\t\"{}\"\n }}\n}}", lib.display())).unwrap();
    assert_eq!(game::find_in_steam(&steam), Some(lib.join("steamapps/common/Icarus")));
    assert_eq!(game::libraries(r#""path"  "W:\\SteamLibrary""#), [PathBuf::from(r"W:\SteamLibrary")]);
    assert_eq!(game::from_chosen(&w.mods().parent().unwrap().parent().unwrap().to_path_buf()), Some(w.root.join("Icarus")));
    assert!(game::from_chosen(Path::new("/tmp")).is_none());
}

/// Needs the network: cargo test -- --ignored
#[test]
#[ignore]
fn downloads_and_installs_the_real_ue4ss() {
    let w = World::new();
    let win64 = w.mods().parent().unwrap().parent().unwrap().to_path_buf();
    fs::remove_dir_all(win64.join("ue4ss")).unwrap();
    let mut m = Manager::new(&w.root.join("home"), Source::GitHub).with_running(|| Ok(false));
    m.choose(&w.root.join("Icarus")).unwrap();
    m.install_ue4ss().unwrap();
    assert!(win64.join("dwmapi.dll").is_file() && win64.join("ue4ss/UE4SS.dll").is_file());
    assert!(m.view().ue4ss && m.install_ue4ss().is_err());
}

#[test]
fn asks_to_confirm_the_folder_it_found() {
    let w = World::new();
    let start = || Manager::new(&w.root.join("home"), Source::Folder(w.root.join("releases"))).with_running(|| Ok(false));
    let mut m = start();
    let v = m.view();
    assert_eq!((v.icarus, v.found), (None, vec![w.root.join("Icarus")]));
    assert!(m.install(BOX, None).unwrap_err().contains("Confirm"));
    // A test copy never works on another folder, such as the real game.
    let other = World::new();
    assert!(m.choose(&other.root.join("Icarus")).is_err());
    m.choose(&w.root.join("Icarus/Icarus")).unwrap();
    let v = start().view();
    assert_eq!((v.icarus, v.found.len()), (Some(w.root.join("Icarus")), 0));
    // Moved away since: it asks again.
    fs::rename(w.root.join("Icarus"), w.root.join("Moved")).unwrap();
    let v = start().view();
    assert_eq!((v.icarus, v.found.len()), (None, 0));
}

#[test]
fn searches_the_usual_folders() {
    let w = World::new();
    let game = w.root.join("SteamLibrary/steamapps/common/Icarus");
    fs::create_dir_all(game.parent().unwrap()).unwrap();
    fs::rename(w.root.join("Icarus"), &game).unwrap();
    assert_eq!(game::in_usual_folders([w.root.join("nothing"), w.root.clone()].into_iter()), [game]);
}

#[test]
fn every_mod_is_in_one_group() {
    use manager_core::catalog::{GROUPS, MODS};
    let grouped: Vec<_> = GROUPS.iter().flat_map(|g| g.folders).copied().collect();
    assert_eq!(grouped, MODS.iter().map(|m| m.folder).collect::<Vec<_>>());
}

fn own_release(w: &World, version: &str, bytes: Vec<u8>) {
    let sha: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    fs::write(w.root.join("releases/own.zip"), bytes).unwrap();
    fs::write(w.root.join("releases/icarus-field-kit.json"), format!(
        r#"[{{"tag_name":"{version}","assets":[{{"name":"IcarusFieldKit-{version}.zip","browser_download_url":"own.zip","digest":"sha256:{sha}"}}]}}]"#)).unwrap();
}

#[test]
fn updates_itself() {
    let w = World::new();
    let dir = w.root.join("app");
    fs::create_dir_all(&dir).unwrap();
    let (exe, dll) = (dir.join("Renamed by the player.exe"), dir.join("WebView2Loader.dll"));
    fs::write(&exe, "old").unwrap();
    fs::write(&dll, "old dll").unwrap();
    let mut m = w.manager();
    assert_eq!(m.update_self(&exe, None), Ok(None), "no release");
    own_release(&w, "v0.0.1", zip(&[("App.exe", "older")]));
    assert_eq!(m.update_self(&exe, None), Ok(None), "never goes to an older version by itself");
    for bad in [zip(&[("readme.txt", "x")]), zip(&[("a.exe", "1"), ("b.exe", "2")]), b"no zip".to_vec()] {
        own_release(&w, "v99.0.0", bad);
        assert!(m.update_self(&exe, None).is_err());
        assert_eq!(fs::read_to_string(&exe).unwrap(), "old");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2, "nothing left over");
    }
    own_release(&w, "v99.0.0", zip(&[("App.exe", "new"), ("WebView2Loader.dll", "new dll"), ("LICENSE", "x")]));
    assert_eq!(m.update_self(&exe, None), Ok(Some("99.0.0".into())));
    assert_eq!(fs::read_to_string(&exe).unwrap(), "new");
    assert_eq!(fs::read_to_string(&dll).unwrap(), "new dll");
    assert!(manager_core::own::clean_up(&exe));
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
}

#[test]
fn moves_a_mod_from_its_old_name() {
    use catalog::ModInfo;
    let info = ModInfo { folder: "New_Box", old_folders: &["OldBox"], repo: "", name: "", about: "", key: "", server: false, simulation: "" };
    let w = World::new();
    let place = Place { ue4ss: w.mods().parent().unwrap().into() };
    let new = zip(&[("New_Box/Scripts/main.lua", "new code"), ("New_Box/enabled.txt", "")]);
    let list = "OldBox : 1\nKeybinds : 1\n";
    w.write("mods.txt", list);
    w.write("OldBox/Scripts/main.lua", "old code");
    w.write("OldBox/boxes_A.txt", "in folder");
    w.write("OldBox_boxes_B.txt", "beside");
    w.write("OldBox_settings.txt", "old settings");
    w.write("New_Box_settings.txt", "new settings");
    w.write("OldBoxTest/Scripts/main.lua", "another mod");
    assert_eq!(place.folder(&info), Some("OldBox"));

    place.install(&info, "1.0.0", &new).unwrap();
    assert_eq!(place.folder(&info), Some("New_Box"));
    assert!(!w.mods().join("OldBox").exists());
    assert_eq!(w.read("New_Box/Scripts/main.lua"), "new code");
    assert_eq!(w.read("New_Box/boxes_A.txt"), "in folder");
    assert_eq!(w.read("New_Box_boxes_B.txt"), "beside");
    assert_eq!(w.read("New_Box_settings.txt"), "new settings");
    assert!(!w.mods().join("OldBox_boxes_B.txt").exists() && !w.mods().join("OldBox_settings.txt").exists());
    assert_eq!(w.read("mods.txt"), "OldBox : 0\nKeybinds : 1\n");
    assert!(switch::is_on(&w.mods(), "New_Box") && !switch::is_on(&w.mods(), "OldBox"));
    assert_eq!(w.read("OldBoxTest/Scripts/main.lua"), "another mod");

    // Both names at once, switched off: one copy is left, and it stays off.
    w.write("OldBox/Scripts/main.lua", "old code");
    switch::set(&w.mods(), "New_Box", false).unwrap();
    place.install(&info, "1.0.0", &new).unwrap();
    assert!(!w.mods().join("OldBox").exists() && !switch::is_on(&w.mods(), "New_Box"));
}

#[test]
fn a_check_without_releases_counts_and_one_without_an_answer_does_not() {
    let w = World::new();
    let mut m = w.manager();
    let first = m.view().checked_at;
    assert!(first > 0);
    fs::write(w.root.join("releases/icarus-field-kit-minimap.json"), "no answer").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    assert!(m.check().unwrap_err().starts_with("Could not check for updates."));
    assert_eq!(m.view().checked_at, first);
}

#[test]
fn opens_only_web_links() {
    let mut m = World::new().manager();
    let mut open = |url: &str| m.call("open", &serde_json::json!({ "url": url }));
    assert!(open("https://github.com/javidigani/icarus-field-kit-minimap#readme").is_ok());
    for bad in ["", "http://a.b", "file:///C:/a.exe", "C:\\a.exe", "https://a.b\" & calc"] { assert!(open(bad).is_err(), "{bad}"); }
}

/// As when a console or an Explorer window is open in the mod's folder, or in the one from before the rename.
#[cfg(windows)]
#[test]
fn updates_while_another_program_has_the_folder_open() {
    use std::os::windows::fs::OpenOptionsExt;
    let mut w = World::new();
    w.release("v1.1.0");
    for folder in [BOX, "IcarusDumpBox"] {
        w.write(&format!("{folder}/Scripts/main.lua"), "by hand");
        w.write(&format!("{folder}/viewer/map.png"), "a map");
    }
    // What Windows itself holds for a program that works in a folder: others can't move or delete it.
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000; // needed to open a folder
    let open: Vec<_> = [BOX, "IcarusDumpBox"].iter().flat_map(|f| [w.mods().join(f), w.mods().join(f).join("viewer")])
        .map(|dir| fs::OpenOptions::new().read(true).share_mode(3).custom_flags(FILE_FLAG_BACKUP_SEMANTICS).open(dir).unwrap()).collect();
    assert!(fs::rename(w.mods().join(BOX), w.mods().join("elsewhere")).is_err(), "Windows holds the folder");
    let mut m = w.manager();
    let result = m.install(BOX, None);
    let (now, kept, old) = (the_box(&m), backups(&w).len(), w.mods().join("IcarusDumpBox/Scripts/main.lua").exists());
    drop(open);
    result.unwrap();
    assert_eq!((now.version.as_deref(), kept, old), (Some("1.1.0"), 2, false));
    assert_eq!(w.read(&format!("{BOX}/viewer/map.png")), "a map");
}

#[cfg(windows)]
#[test]
fn a_file_in_use_leaves_the_mod_as_it_was() {
    use std::os::windows::fs::OpenOptionsExt;
    let mut w = World::new();
    w.release("v1.1.0");
    for file in ["Scripts/main.lua", "Scripts/z.lua", "enabled.txt"] { w.write(&format!("{BOX}/{file}"), file); }
    let mut m = w.manager();
    // Others may read it, but not move it.
    let held = fs::OpenOptions::new().read(true).share_mode(1).open(w.mods().join(BOX).join("Scripts/z.lua")).unwrap();
    let error = m.install(BOX, None).unwrap_err();
    assert!(error.contains("z.lua") && error.contains("Nothing was changed"), "{error}");
    for file in ["Scripts/main.lua", "Scripts/z.lua", "enabled.txt"] { assert_eq!(w.read(&format!("{BOX}/{file}")), file); }
    assert!(the_box(&m).state == "hand" && backups(&w).is_empty());
    drop(held);
    m.install(BOX, None).unwrap();
}

#[test]
fn says_whether_the_manager_is_the_newest() {
    let w = World::new();
    let mut m = w.manager();
    let own = |m: &Manager| { let v = m.view(); (v.own_newest, v.own_update) };
    assert_eq!(own(&m), (Some(env!("CARGO_PKG_VERSION").into()), false), "no release");
    own_release(&w, "v99.0.0", vec![]);
    m.check().unwrap();
    assert_eq!(own(&m), (Some("99.0.0".into()), true));
    assert_eq!(m.view().own_releases[0].version, "99.0.0");
    // Not known after a check without an answer.
    fs::write(w.root.join("releases/icarus-field-kit.json"), "no answer").unwrap();
    assert!(m.check().is_err());
    assert_eq!(own(&m), (None, false));
}

#[test]
fn turns_mods_on_and_off_while_the_game_runs() {
    let mut w = World::new();
    w.release("v1.1.0");
    let mut m = w.manager().with_running(|| Ok(true));
    m.set_on(BOX, true).unwrap(); // installs it
    assert!(the_box(&m).on && the_box(&m).version.as_deref() == Some("1.1.0"));
    m.set_on(BOX, false).unwrap();
    assert!(!the_box(&m).on);
    w.release("v1.2.0");
    m.check().unwrap();
    m.set_on(BOX, true).unwrap();
    assert_eq!(the_box(&m).version.as_deref(), Some("1.1.0"), "turning it on is no update");
    assert!(m.install(BOX, None).is_err());
}

#[test]
fn welcomes_new_players_and_shows_news_after_an_update() {
    let w = World::new();
    let open = || {
        let m = Manager::new(&w.root.join("home"), Source::Folder(w.root.join("releases"))).with_running(|| Ok(false));
        let v = m.view();
        (m, v.welcome, v.news.is_some())
    };
    let settings = |json: serde_json::Value| fs::write(w.root.join("home/settings.json"), json.to_string()).unwrap();
    assert!(matches!(open(), (_, true, false)));
    let mut m = open().0;
    m.seen().unwrap();
    assert!(!m.view().welcome && m.view().news.is_none());
    assert!(matches!(open(), (_, false, false)), "only once");
    // Someone new who confirms the folder gets no release notes, then or the next time.
    fs::remove_dir_all(w.root.join("home")).unwrap();
    let (mut m, ..) = open();
    m.choose(&w.root.join("Icarus")).unwrap();
    assert!(m.view().news.is_none());
    assert!(matches!(open(), (_, false, false)));
    // Updated from the version before, and from one that didn't keep what was seen.
    settings(serde_json::json!({ "seen": "0.9.0" }));
    assert!(matches!(open(), (_, false, true)));
    settings(serde_json::json!({ "confirmed": w.root.join("Icarus") }));
    assert!(matches!(open(), (_, false, true)));
    settings(serde_json::json!({ "seen": "99.0.0" }));
    assert!(matches!(open(), (_, false, false)), "not after going back");
}

#[test]
fn the_release_notes_are_for_this_version_and_short() {
    let notes = include_str!("../../RELEASE_NOTES.md");
    assert_eq!(notes.lines().next().unwrap().trim(), format!("# {}", env!("CARGO_PKG_VERSION").split('-').next().unwrap()), "a test version has the notes of the version it becomes");
    assert!(notes.len() < 400, "players read these in a pop-up");
}

#[test]
fn the_switch_only_shows_test_versions() {
    let mut w = World::new();
    w.release("v1.2.0");
    for n in 1..=7 { w.release(&format!("v1.3.0-test.{n}")); }
    let mut m = w.manager();
    let main = format!("{BOX}/Scripts/main.lua");
    let labels = format!("{BOX}_boxes_A.txt");
    m.install(BOX, None).unwrap();
    m.set_auto_all(true).unwrap();
    assert_eq!((the_box(&m).newest.as_deref(), the_box(&m).releases.len()), (Some("1.2.0"), 1), "not on offer");
    assert!(m.install(BOX, Some("1.3.0-test.1")).is_err());

    // Every step keeps the saved files, and more than five test versions don't push out the ones from before.
    w.write(&labels, "before");
    m.set_tests(BOX, Some(true)).unwrap();
    for n in 1..=7 {
        m.install(BOX, Some(&format!("1.3.0-test.{n}"))).unwrap();
        w.write(&labels, &format!("test {n}"));
    }
    let v = the_box(&m);
    assert!(v.testing && !v.update && v.version.as_deref() == Some("1.3.0-test.7"));

    // Hidden again: nothing moves, and the installed one is still listed.
    let v = m.call("set_tests", &serde_json::json!({ "folder": BOX, "tests": false })).unwrap();
    assert!(v["note"].is_null());
    let v = the_box(&m);
    assert!(v.testing && !v.update && !v.due && v.version.as_deref() == Some("1.3.0-test.7"));
    assert_eq!(v.releases.iter().map(|r| r.version.as_str()).collect::<Vec<_>>(), ["1.3.0-test.7", "1.2.0"]);

    // Going back by hand restores the files from before.
    m.install(BOX, Some("1.2.0")).unwrap();
    assert_eq!((w.read(&main), w.read(&labels)), ("code v1.2.0".into(), "before".into()));
    assert!(!the_box(&m).held && !the_box(&m).due);
}

#[test]
fn automatic_updates_skip_test_versions_and_replace_them_with_newer_releases() {
    let mut w = World::new();
    for v in ["v1.1.0", "v1.2.0", "v1.3.0-test.1"] { w.release(v); }
    let mut m = w.manager();
    let main = format!("{BOX}/Scripts/main.lua");
    m.set_auto_all(true).unwrap();
    m.set_tests_all(true).unwrap();
    m.set_on(BOX, true).unwrap();
    let v = the_box(&m);
    assert_eq!((v.version.as_deref(), v.newest.as_deref(), v.test_ready.as_deref()), (Some("1.2.0"), Some("1.2.0"), Some("1.3.0-test.1")));
    assert!(!v.update && m.auto_update().0.is_empty());

    // Picked by hand. Newer test versions don't replace it, the published version does.
    m.install(BOX, Some("1.3.0-test.1")).unwrap();
    w.write(&format!("{BOX}_boxes_A.txt"), "during");
    w.release("v1.3.0-test.2");
    m.check().unwrap();
    assert!(m.auto_update().0.is_empty() && the_box(&m).test_ready.as_deref() == Some("1.3.0-test.2"));
    w.release("v1.3.0");
    m.set_auto_all(false).unwrap();
    m.check().unwrap();
    assert!(the_box(&m).update && m.auto_update().0.is_empty(), "by hand stays by hand");
    m.set_auto_all(true).unwrap();
    m.set_tests_all(false).unwrap();
    assert_eq!(m.auto_update().0, ["Box Sorting"]);
    assert_eq!((w.read(&main), w.read(&format!("{BOX}_boxes_A.txt"))), ("code v1.3.0".into(), "during".into()));
    assert_eq!(the_box(&m).test_ready, None);

    // Back on an older release, or on a test version of one: it stays until something newer than 1.3.0 is out.
    m.set_tests_all(true).unwrap();
    for older in ["1.3.0-test.2", "1.1.0"] {
        m.install(BOX, Some(older)).unwrap();
        m.check().unwrap();
        assert!(the_box(&m).held && the_box(&m).update && m.auto_update().0.is_empty());
    }
    w.release("v1.4.0-test.1");
    m.check().unwrap();
    assert!(m.auto_update().0.is_empty());
    w.release("v1.3.1");
    m.check().unwrap();
    assert!(!the_box(&m).held);
    assert_eq!(m.auto_update().0, ["Box Sorting"]);
    assert_eq!(w.read(&main), "code v1.3.1");
}

#[test]
fn experimental_mods_only_show_with_test_versions() {
    let mut w = World::new();
    w.release("v0.1.0");
    let mut m = w.manager();
    let shown = |m: &Manager| m.view().mods.iter().any(|x| x.info.folder == BOX);
    let group = |m: &Manager| m.view().groups.iter().find(|g| g.folders.contains(&BOX)).map(|g| g.name);
    assert!(!shown(&m) && group(&m).is_none());
    m.set_tests_all(true).unwrap();
    assert_eq!(group(&m), Some("Experiments"));
    m.set_on(BOX, true).unwrap();
    assert!(the_box(&m).on && the_box(&m).experimental);
    // Experimental versions are test versions too, so they only update by hand.
    w.release("v0.2.0");
    w.release("v0.3.0-test.1");
    m.set_auto_all(true).unwrap();
    m.check().unwrap();
    let v = the_box(&m);
    assert_eq!((v.update, v.due, v.newest.as_deref(), v.test_ready.as_deref()), (true, false, Some("0.2.0"), Some("0.3.0-test.1")));
    m.install(BOX, None).unwrap();
    assert_eq!(the_box(&m).version.as_deref(), Some("0.2.0"));
    m.set_tests_all(false).unwrap();
    assert!(!shown(&m) && !switch::is_on(&w.mods(), BOX) && w.mods().join(BOX).exists());
    // 1.0.0 makes it one of the standard mods, for everyone.
    w.release("v1.0.0");
    m.check().unwrap();
    assert_eq!(group(&m), Some("Find your things"));
    let v = the_box(&m);
    assert!(v.due && !v.on);
}

#[test]
fn the_manager_gets_its_own_test_versions() {
    let w = World::new();
    let exe = w.root.join("App.exe");
    fs::write(&exe, "old").unwrap();
    own_release(&w, "v99.0.0-test.1", zip(&[("App.exe", "test")]));
    let mut m = w.manager();
    m.check().unwrap();
    assert!(m.view().own_test.is_none() && m.update_self(&exe, Some("99.0.0-test.1")).is_err());
    m.set_tests_all(true).unwrap();
    let v = m.view();
    assert_eq!((v.own_update, v.own_test.as_deref()), (false, Some("99.0.0-test.1")));
    assert_eq!(m.update_self(&exe, None), Ok(None), "not by itself");
    assert_eq!(m.update_self(&exe, Some("99.0.0-test.1")), Ok(Some("99.0.0-test.1".into())));
    assert_eq!(fs::read_to_string(&exe).unwrap(), "test");
}

/// 1.5.0 only kept that the player went back, not from what.
#[test]
fn a_mod_held_by_an_earlier_version_moves_on_too() {
    let mut w = World::new();
    w.release("v1.1.0");
    w.release("v1.2.0");
    let mut m = w.manager();
    m.set_auto_all(true).unwrap();
    m.install(BOX, Some("1.1.0")).unwrap();
    let file = w.root.join("home/settings.json");
    let mut saved: serde_json::Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    saved["mods"][BOX].as_object_mut().unwrap().remove("passed").unwrap();
    fs::write(&file, saved.to_string()).unwrap();
    let mut m = Manager::new(&w.root.join("home"), Source::Folder(w.root.join("releases"))).with_running(|| Ok(false));
    assert!(m.auto_update().0.is_empty());
    w.release("v1.3.0");
    m.check().unwrap();
    assert_eq!(m.auto_update().0, ["Box Sorting"]);
}

/// Settings from 1.4.0, with releases it had looked up.
#[test]
fn keeps_the_settings_of_earlier_versions() {
    let w = World::new();
    drop(w.manager());
    let file = w.root.join("home/settings.json");
    let mut saved: serde_json::Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    saved.as_object_mut().unwrap().remove("tests");
    saved["own"] = serde_json::json!([{ "version": "1.4.0", "date": "", "notes": "", "prerelease": false, "url": "", "sha256": "" }]);
    fs::write(&file, saved.to_string()).unwrap();
    let m = Manager::new(&w.root.join("home"), Source::Folder(w.root.join("releases"))).with_running(|| Ok(false));
    assert!(m.view().icarus.is_some());
}

const BEFORE: &str = "IcarusVanillaPlus_BoxSorting";

/// A player of 1.5.1, with the mod and its saved files under the name from then.
#[test]
fn moves_everything_from_the_vanilla_plus_names() {
    let mut w = World::new();
    w.release_as(BEFORE, "v1.1.0");
    w.write(&format!("{BEFORE}/Scripts/main.lua"), "code v1.1.0");
    w.write(&format!("{BEFORE}/mod-manager.json"), r#"{"version":"1.1.0","files":["Scripts/main.lua"]}"#);
    w.write(&format!("{BEFORE}/in_folder.txt"), "mine");
    w.write(&format!("{BEFORE}_boxes_A.txt"), "labels");
    w.write("IcarusDumpBox_boxes_B.txt", "older labels");
    w.write("IcarusVanillaPlus_menu.txt", "KEY = G");
    w.write("mods.txt", &format!("{BEFORE} : 1\nKeybinds : 1\n"));
    let own = w.mods().parent().unwrap().join("IcarusVanillaPlus/backups").join(BEFORE).join("1-0-by-hand");
    fs::create_dir_all(own.join("mod")).unwrap();
    fs::write(own.join("info.json"), r#"{"id":"1-0-by-hand","version":null,"at":1,"folder":"IcarusDumpBox"}"#).unwrap();
    fs::create_dir_all(w.root.join("old home")).unwrap();
    fs::write(w.root.join("old home/settings.json"), serde_json::json!({ "confirmed": w.root.join("Icarus"), "seen": "1.5.1",
        "auto": true, "mods": { BEFORE: { "auto": false } } }).to_string()).unwrap();

    take_over(&w.root.join("home"), &w.root.join("old home"));
    let mut m = Manager::new(&w.root.join("home"), Source::Folder(w.root.join("releases"))).with_running(|| Ok(false));
    m.check().unwrap();
    let v = the_box(&m);
    assert!(m.view().news.is_some() && m.view().auto && v.auto == Some(false), "the settings came along");
    assert_eq!((v.state, v.version.as_deref(), v.on, v.update), ("managed", Some("1.1.0"), true, false));
    assert_eq!(backups(&w).len(), 1);

    // Still usable under the name from before, until there is a version with the new one.
    m.set_on(BOX, false).unwrap();
    assert_eq!(w.read("mods.txt"), format!("{BEFORE} : 0\nKeybinds : 1\n"));
    m.set_on(BOX, true).unwrap();
    w.release("v1.2.0");
    m.check().unwrap();
    m.set_auto(BOX, None).unwrap();
    assert_eq!(m.auto_update().0, ["Box Sorting"]);
    let v = the_box(&m);
    assert_eq!((v.version.as_deref(), v.on), (Some("1.2.0"), true));
    assert_eq!(w.read(&format!("{BOX}/in_folder.txt")), "mine");
    assert_eq!(w.read(&format!("{BOX}_boxes_A.txt")), "labels");
    assert_eq!(w.read(&format!("{BOX}_boxes_B.txt")), "older labels");
    assert_eq!(w.read("IcarusVanillaPlus_menu.txt"), "KEY = G", "belongs to no single mod");
    let left: Vec<_> = fs::read_dir(w.mods()).unwrap().flatten().map(|e| e.file_name().into_string().unwrap())
        .filter(|n| n.starts_with(BEFORE) || n.starts_with("IcarusDumpBox")).collect();
    assert!(left.is_empty(), "{left:?}");
    assert_eq!(backups(&w).len(), 2);

    // Back to a version from before the rename, and forward again.
    w.write(&format!("{BOX}_boxes_A.txt"), "newer labels");
    m.install(BOX, Some("1.1.0")).unwrap();
    assert!(!w.mods().join(BOX).exists() && the_box(&m).on);
    assert_eq!(w.read(&format!("{BEFORE}/Scripts/main.lua")), "code v1.1.0");
    assert_eq!(w.read(&format!("{BEFORE}_boxes_A.txt")), "newer labels");
    m.install(BOX, None).unwrap();
    assert!(!w.mods().join(BEFORE).exists() && the_box(&m).on);
    assert_eq!(w.read(&format!("{BOX}_boxes_A.txt")), "newer labels");
}

#[test]
fn settings_are_only_taken_over_once() {
    let w = World::new();
    let (home, old) = (w.root.join("home"), w.root.join("old home"));
    take_over(&home, &old);
    assert!(!home.exists());
    fs::create_dir_all(&old).unwrap();
    fs::write(old.join("settings.json"), "old").unwrap();
    take_over(&home, &old);
    fs::write(home.join("settings.json"), "new").unwrap();
    take_over(&home, &old);
    assert_eq!(fs::read_to_string(home.join("settings.json")).unwrap(), "new");
}

#[test]
fn tries_the_setup_file_once() {
    let w = World::new();
    assert_eq!(w.manager().setup_file(), Ok(None), "no release");
    let version = env!("CARGO_PKG_VERSION");
    let sha: String = Sha256::digest(b"setup").iter().map(|b| format!("{b:02x}")).collect();
    fs::write(w.root.join("releases/IcarusFieldKit-Setup.exe"), "setup").unwrap();
    fs::write(w.root.join("releases/icarus-field-kit.json"), format!(
        r#"[{{"tag_name":"v{version}","assets":[{{"name":"IcarusFieldKit-Setup.exe","browser_download_url":"IcarusFieldKit-Setup.exe","digest":"sha256:{sha}"}}]}}]"#)).unwrap();
    let file = w.manager().setup_file().unwrap().unwrap();
    assert_eq!(fs::read_to_string(file).unwrap(), "setup");
    assert_eq!(w.manager().setup_file(), Ok(None));
}

/// Needs the network. Copies from before the repos were renamed still ask for them under the old
/// names, and GitHub sends them on.
#[test]
#[ignore]
fn finds_releases_through_a_repo_s_old_name() {
    let found = Source::GitHub.list("icarus-minimap", &["IcarusVanillaPlus_Minimap"], ".zip").unwrap();
    assert!(found.iter().any(|r| r.version == "1.2.0"));
}

#[test]
fn opening_uses_the_version_list_once() {
    let w = World::new();
    let folder = "IcarusFieldKit_BoxSorting";
    let box_repo = w.root.join("releases/icarus-field-kit-box-sorting.json");
    let listed = |v: &str| serde_json::json!({
        "icarus-field-kit-box-sorting": [{ "tag_name": format!("v{v}"), "assets": [{ "name": format!("{folder}-v{v}.zip"), "browser_download_url": "x", "digest": "sha256:00" }] }],
        "icarus-field-kit": [{ "tag_name": "v99.0.0", "assets": [{ "name": "IcarusFieldKit-v99.0.0.zip", "browser_download_url": "x", "digest": "sha256:00" }] }],
    }).to_string();
    fs::write(w.root.join("releases/versions.json"), listed("7.0.0")).unwrap();
    fs::write(&box_repo, "[]").unwrap();
    let start = || {
        let mut m = Manager::new(&w.root.join("home"), Source::Folder(w.root.join("releases"))).with_running(|| Ok(false));
        m.choose(&w.root.join("Icarus")).unwrap();
        m
    };
    let mut m = start();
    m.check().unwrap();
    assert_eq!(the_box(&m).newest.as_deref(), Some("7.0.0"));
    assert_eq!(m.view().own_newest.as_deref(), Some("99.0.0"));
    // "Check for updates" asks the repos themselves.
    m.check().unwrap();
    assert_eq!((the_box(&m).newest, m.view().own_newest.as_deref()), (None, Some(env!("CARGO_PKG_VERSION"))));
    // So does a start that ends an update: that opening was counted already.
    let mut m = start().after_update(true);
    m.check().unwrap();
    assert_eq!(the_box(&m).newest, None);
    // A list that can't be read is no problem.
    fs::write(w.root.join("releases/versions.json"), "no answer").unwrap();
    start().check().unwrap();
}
