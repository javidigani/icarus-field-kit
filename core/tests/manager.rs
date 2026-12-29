use manager_core::{game, install::Data, manager::Manager, releases::{parse, Source}, switch};
use sha2::{Digest, Sha256};
use std::{fs, io::Write, path::{Path, PathBuf}, sync::atomic::{AtomicU32, Ordering}};

const BOX: &str = "IcarusDumpBox";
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
    fn release_zip(&mut self, v: &str, bytes: Vec<u8>, sha: Option<String>) {
        let name = format!("{BOX}-{v}.zip");
        let sha = sha.unwrap_or_else(|| Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect());
        fs::write(self.root.join("releases").join(&name), bytes).unwrap();
        self.releases.push(format!(r#"{{"tag_name":"{v}","published_at":"2026-12-29T00:00:00Z","body":"n","assets":[{{"name":"{name}","browser_download_url":"{name}","digest":"sha256:{sha}"}}]}}"#));
        fs::write(self.root.join("releases/icarus-box-sorting.json"), format!("[{}]", self.releases.join(","))).unwrap();
    }
    fn release(&mut self, v: &str) {
        let main = format!("code {v}");
        let own = format!("{BOX}/Scripts/only_{v}.lua");
        self.release_zip(v, zip(&[("LICENSE", "x"), (&format!("{BOX}/Scripts/main.lua"), &main), (&own, ""), (&format!("{BOX}/enabled.txt"), "")]), None);
    }
    fn manager(&self) -> Manager {
        let mut m = Manager::new(&self.root.join("home"), Source::Folder(self.root.join("releases"))).with_running(|| Ok(false));
        m.choose(&self.root.join("Icarus")).unwrap();
        m.check(true).unwrap();
        m
    }
}
impl Drop for World { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.root); } }

fn the_box(m: &Manager) -> manager_core::manager::ModView {
    m.view().mods.into_iter().find(|x| x.info.folder == BOX).unwrap()
}

#[test]
fn installs_updates_and_keeps_saved_files() {
    let mut w = World::new();
    w.release("v0.1.0");
    let mut m = w.manager();
    m.install(BOX, None).unwrap();
    let v = the_box(&m);
    assert_eq!((v.state, v.version.as_deref(), v.on, v.update), ("managed", Some("0.1.0"), true, false));
    w.write(&format!("{BOX}_boxes_A.txt"), "labels");
    w.write(&format!("{BOX}/in_folder.txt"), "mine");
    w.release("v0.2.0");
    m.check(true).unwrap();
    assert!(the_box(&m).update);
    m.install(BOX, None).unwrap();
    assert_eq!(w.read(&format!("{BOX}/Scripts/main.lua")), "code v0.2.0");
    assert!(!w.mods().join(BOX).join("Scripts/only_v0.1.0.lua").exists());
    assert_eq!(w.read(&format!("{BOX}/in_folder.txt")), "mine");
    assert_eq!(w.read(&format!("{BOX}_boxes_A.txt")), "labels");
}

#[test]
fn going_back_can_keep_or_restore_saved_files() {
    let mut w = World::new();
    w.release("v0.1.0");
    let mut m = w.manager();
    m.install(BOX, None).unwrap();
    w.write(&format!("{BOX}_boxes_A.txt"), "old labels");
    w.release("v0.2.0");
    m.check(true).unwrap();
    m.install(BOX, None).unwrap();
    w.write(&format!("{BOX}_boxes_A.txt"), "new labels");
    w.write(&format!("{BOX}_boxes_B.txt"), "new file");
    let id = the_box(&m).backups[0].id.clone();
    m.go_back(BOX, &id, Data::Keep).unwrap();
    assert_eq!(w.read(&format!("{BOX}/Scripts/main.lua")), "code v0.1.0");
    assert_eq!(w.read(&format!("{BOX}_boxes_A.txt")), "new labels");
    let v = the_box(&m);
    assert!(v.held && v.update && v.version.as_deref() == Some("0.1.0"));
    // Held: not updated by itself, even with updates on.
    m.set_auto_all(true).unwrap();
    assert!(m.auto_update().0.is_empty());
    m.go_back(BOX, &id, Data::Then).unwrap();
    assert_eq!(w.read(&format!("{BOX}_boxes_A.txt")), "old labels");
    assert!(!w.mods().join(format!("{BOX}_boxes_B.txt")).exists());
    // The newer labels are still in a backup.
    let b = the_box(&m).backups;
    let kept = w.mods().parent().unwrap().join("IcarusVanillaPlus/backups").join(BOX).join(&b[0].id).join("kept");
    assert_eq!(fs::read_to_string(kept.join(format!("{BOX}_boxes_A.txt"))).unwrap(), "new labels");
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
    w.release("v0.1.0");
    let mut m = w.manager();
    assert_eq!(the_box(&m).state, "hand");
    m.set_auto_all(true).unwrap();
    assert!(m.auto_update().0.is_empty(), "never replaced without asking");
    m.install(BOX, None).unwrap();
    assert_eq!(w.read(&format!("{BOX}/Scripts/main.lua")), "code v0.1.0");
    assert_eq!(w.read(&format!("{BOX}/Scripts/config.lua")), "my settings");
    assert_eq!(w.read(&format!("{BOX}/boxes_A.txt")), "labels");
    let hand = the_box(&m).backups[0].clone();
    assert_eq!(hand.version, None);
    m.go_back(BOX, &hand.id, Data::Then).unwrap();
    assert_eq!(w.read(&format!("{BOX}/Scripts/main.lua")), "by hand");
    assert_eq!(the_box(&m).state, "hand");
}

#[test]
fn off_clears_both_switches_and_survives_an_update() {
    let mut w = World::new();
    let list = "Other : 1\r\nIcarusDumpBox : 1\r\n\r\n; Built-in keybinds, do not move up!\r\nKeybinds : 1\r\n";
    w.write("mods.txt", list);
    w.release("v0.1.0");
    let mut m = w.manager();
    m.install(BOX, None).unwrap();
    m.set_on(BOX, false).unwrap();
    assert!(!switch::is_on(&w.mods(), BOX));
    assert_eq!(w.read("mods.txt"), list.replace("IcarusDumpBox : 1", "IcarusDumpBox : 0"));
    w.release("v0.2.0");
    m.check(true).unwrap();
    m.install(BOX, None).unwrap();
    assert!(!the_box(&m).on);
    m.set_on(BOX, true).unwrap();
    assert_eq!(w.read("mods.txt"), list);
}

#[test]
fn refuses_bad_zips_and_a_running_game() {
    let mut w = World::new();
    w.release("v0.1.0");
    let mut m = w.manager();
    m.install(BOX, None).unwrap();
    let main = format!("{BOX}/Scripts/main.lua");
    w.release_zip("v0.2.0", zip(&[(&main, "x")]), Some("0".repeat(64)));
    w.release_zip("v0.3.0", zip(&[(&main, "x"), ("IcarusDumpBox/../../evil.lua", "x")]), None);
    w.release_zip("v0.4.0", zip(&[(&main, "x"), ("Other/Scripts/main.lua", "x")]), None);
    m.check(true).unwrap();
    for v in ["0.2.0", "0.3.0", "0.4.0"] {
        assert!(m.install(BOX, Some(v)).is_err(), "{v}");
        assert_eq!(w.read(&main), "code v0.1.0");
    }
    for running in [(|| Ok(true)) as fn() -> manager_core::Result<bool>, || Err("unknown".into())] {
        let mut m = w.manager().with_running(running);
        assert!(m.set_on(BOX, false).is_err() && m.remove(BOX).is_err() && m.install(BOX, Some("0.1.0")).is_err());
    }
    assert!(the_box(&m).on);
}

#[test]
fn removing_leaves_saved_files_and_can_be_undone() {
    let mut w = World::new();
    w.release("v0.1.0");
    let mut m = w.manager();
    m.install(BOX, None).unwrap();
    w.write(&format!("{BOX}_boxes_A.txt"), "labels");
    m.remove(BOX).unwrap();
    assert_eq!(the_box(&m).state, "none");
    assert_eq!(w.read(&format!("{BOX}_boxes_A.txt")), "labels");
    let id = the_box(&m).backups[0].id.clone();
    m.go_back(BOX, &id, Data::Keep).unwrap();
    assert_eq!(the_box(&m).state, "managed");
}

#[test]
fn keeps_five_backups_and_every_hand_copy() {
    let mut w = World::new();
    w.write(&format!("{BOX}/Scripts/main.lua"), "by hand");
    w.release("v0.1.0");
    let mut m = w.manager();
    for _ in 0..9 { m.install(BOX, None).unwrap(); }
    let b = the_box(&m).backups;
    assert_eq!(b.len(), 6);
    assert_eq!(b.iter().filter(|b| b.version.is_none()).count(), 1);
}

#[test]
fn reads_github_releases() {
    let json = r#"[{"tag_name":"v0.9.0","assets":[{"name":"IcarusDumpBox-v0.9.0.zip","browser_download_url":"u","digest":"sha256:AB"}]},
      {"tag_name":"v0.10.0","body":null,"assets":[{"name":"IcarusDumpBox-v0.10.0.zip","browser_download_url":"u","digest":"sha256:cd"}]},
      {"tag_name":"v0.11.0","draft":true,"assets":[]},{"tag_name":"v0.12.0","assets":[{"name":"IcarusDumpBox.zip","browser_download_url":"u","digest":null}]}]"#;
    let v: Vec<_> = parse(json, BOX).unwrap().into_iter().map(|r| r.version).collect();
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
