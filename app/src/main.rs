#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! The window. All work happens in manager-core.
use manager_core::{manager::Manager, releases::Source};
use serde_json::Value;
use std::{path::PathBuf, sync::{Arc, Mutex}};
use tauri::Manager as _;

type Shared = Arc<Mutex<Manager>>;

/// Runs one of manager-core's commands away from the window's thread, so the window stays alive.
#[tauri::command]
async fn call(state: tauri::State<'_, Shared>, name: String, args: Value) -> Result<Value, String> {
    let manager = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        if name == "choose" {
            let picked = rfd::FileDialog::new().set_title("Choose the Icarus folder").pick_folder();
            let mut manager = manager.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(folder) = picked { manager.choose(&folder)?; }
            return manager.call("view", &Value::Null);
        }
        manager.lock().unwrap_or_else(|e| e.into_inner()).call(&name, &args)
    }).await.map_err(|e| e.to_string())?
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

fn main() {
    let mut args = std::env::args_os().skip(1);
    let test = args.next().filter(|a| a == "--test").and_then(|_| args.next()).map(PathBuf::from);
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") { let _ = window.set_focus(); }
        }))
        .register_uri_scheme_protocol("sim", |_, request| simulation(request.uri().path()))
        .setup(move |app| {
            let manager = match test {
                Some(dir) => {
                    let mut m = Manager::new(&dir.join("manager-settings"), Source::Folder(dir.join("releases")));
                    m.choose(&dir.join("Icarus"))?;
                    m
                }
                None => Manager::new(&app.path().app_local_data_dir()?, Source::GitHub),
            };
            app.manage(Arc::new(Mutex::new(manager)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![call])
        .run(tauri::generate_context!())
        .expect("could not open the window");
}
