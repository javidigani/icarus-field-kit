#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! The window. All work happens in manager-core.
use manager_core::{catalog, manager::{self, Manager}, own, releases::Source};
use serde_json::{json, Value};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::{ffi::OsString, path::PathBuf, sync::{Arc, Mutex}, time::Duration};
use tauri::Manager as _;

/// Given to the program that starts after an update, so that a wrong release can't restart it forever.
const UPDATED: &str = "--updated";

struct Shared { manager: Arc<Mutex<Manager>>, updated: bool }

/// Runs one of manager-core's commands away from the window's thread, so the window stays alive.
#[tauri::command]
async fn call(app: tauri::AppHandle, state: tauri::State<'_, Shared>, name: String, args: Value) -> Result<Value, String> {
    let (manager, updated) = (state.manager.clone(), state.updated);
    tauri::async_runtime::spawn_blocking(move || {
        let lock = || manager.lock().unwrap_or_else(|e| e.into_inner());
        match name.as_str() {
            "choose" => {
                let picked = rfd::FileDialog::new().set_title("Choose the Icarus folder").pick_folder();
                let mut manager = lock();
                if let Some(folder) = picked { manager.choose(&folder)?; }
                manager.call("view", &Value::Null)
            }
            "update_self" => {
                let mut manager = lock();
                let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                if let Some(setup) = setup_file(&mut manager, &exe) {
                    std::process::Command::new(setup).raw_arg(format!("/S /R /ARGS {}", arguments())).spawn()
                        .map_err(|e| format!("The setup file could not be started: {e}"))?;
                    app.exit(0);
                    return Ok(json!({ "restarting": true }));
                }
                // Not again right after an update, unless the player asks for it.
                let asked = args["asked"] == true;
                if (asked || !updated) && manager.update_self(&exe, args["version"].as_str())?.is_some() {
                    restart(&app, exe)?;
                    return Ok(json!({ "restarting": true }));
                }
                let mut view = manager.call("view", &Value::Null)?;
                if updated && !asked { view["note"] = json!(format!("The manager updated itself to {}.", env!("CARGO_PKG_VERSION"))); }
                Ok(view)
            }
            _ => lock().call(&name, &args),
        }
    }).await.map_err(|e| e.to_string())?
}

/// Only for a copy installed as the "Icarus Vanilla+ Mod Manager". Without the setup file, it
/// works on under that name, so that is no problem to report.
fn setup_file(manager: &mut Manager, exe: &std::path::Path) -> Option<PathBuf> {
    if !own::is_installed_as(exe, catalog::OLD_PRODUCT) { return None; }
    manager.setup_file().ok().flatten()
}

/// What this program was started with, for the one that the setup file starts.
fn arguments() -> String {
    let args = std::env::args().skip(1).filter(|a| a != UPDATED).map(|a| format!("\"{a}\""));
    args.chain([UPDATED.to_string()]).collect::<Vec<_>>().join(" ")
}

fn restart(app: &tauri::AppHandle, exe: PathBuf) -> Result<(), String> {
    tauri_plugin_single_instance::destroy(app); // or the new program would hand over to this one
    std::process::Command::new(exe).args(std::env::args_os().skip(1).filter(|a| a != UPDATED)).arg(UPDATED).spawn()
        .map_err(|e| format!("The manager updated itself. Close it and open it again to use the new version. ({e})"))?;
    app.exit(0);
    Ok(())
}

/// A mod's simulation, by folder name. It gets its own address and rules, so it can run its own
/// scripts but can't load anything, reach the network or call into the app.
fn simulation(path: &str) -> tauri::http::Response<&'static [u8]> {
    let page = manager_core::catalog::find(path.trim_matches('/')).map(|m| m.simulation);
    tauri::http::Response::builder()
        .status(if page.is_some() { 200 } else { 404 })
        .header("Content-Type", "text/html; charset=utf-8")
        .header("Content-Security-Policy", include_str!("../simulation-csp.txt").trim())
        .body(page.unwrap_or_default().as_bytes())
        .unwrap()
}

/// Finishes an update: waits a little for the program from before it to close, then removes its files.
fn clean_up(product: String) {
    std::thread::spawn(move || {
        let Ok(exe) = std::env::current_exe() else { return };
        own::show_version(&exe, &product, env!("CARGO_PKG_VERSION"));
        for _ in 0..20 {
            if own::clean_up(&exe) { return; }
            std::thread::sleep(Duration::from_millis(500));
        }
    });
}

fn main() {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let updated = args.iter().any(|a| a == UPDATED);
    let test = args.iter().position(|a| a == "--test").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") { let _ = window.set_focus(); }
        }))
        .register_uri_scheme_protocol("sim", |_, request| simulation(request.uri().path()))
        .setup(move |app| {
            let window = tauri::WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])?;
            // Lets tests/window.js drive the real window. Only in a test copy, never on a real game.
            // The first part is what the window gets by default.
            #[cfg(windows)]
            let window = match std::env::var("TEST_PORT") {
                Ok(port) if test.is_some() => window.additional_browser_args(&format!(
                    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --remote-debugging-port={port}")),
                _ => window,
            };
            let manager = match test {
                Some(dir) => Manager::new(&dir.join("manager-settings"), Source::Folder(dir.join("releases"))),
                None => {
                    let home = app.path().app_local_data_dir()?;
                    manager::take_over(&home, &home.with_file_name(catalog::OLD_IDENTIFIER));
                    Manager::new(&home, Source::GitHub)
                }
            };
            app.manage(Shared { manager: Arc::new(Mutex::new(manager.after_update(updated))), updated });
            window.build()?; // after the manager is there, because the window asks for it at once
            clean_up(app.package_info().name.clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![call])
        .run(tauri::generate_context!())
        .expect("could not open the window");
}
