//! Runs the window's commands from stdin, one JSON object a line, for tests/window.js.
use manager_core::{manager::Manager, releases::Source};
use std::{io::BufRead, path::PathBuf};

fn main() {
    let dir = PathBuf::from(std::env::args().nth(1).expect("the test folder"));
    let mut m = Manager::new(&dir.join("manager-settings"), Source::Folder(dir.join("releases")));
    for line in std::io::stdin().lock().lines() {
        let ask: serde_json::Value = serde_json::from_str(&line.unwrap()).unwrap();
        let name = ask["name"].as_str().unwrap();
        if name == "update_self" {
            // For the tests: replaces this very program, as the app does.
            let answer = m.update_self(&std::env::current_exe().unwrap(), ask["args"]["version"].as_str());
            println!("{}", serde_json::json!({ "ok": answer.as_ref().ok(), "err": answer.err() }));
            continue;
        }
        let answer = match m.call(name, &ask["args"]) {
            Ok(view) => serde_json::json!({ "ok": view }),
            Err(e) => serde_json::json!({ "err": e }),
        };
        println!("{answer}");
    }
}
