//! The commands the window can send. Each answers with the state to show.
use crate::{catalog, game, manager::Manager, why, Result};
use serde_json::{json, Value};

impl Manager {
    pub fn call(&mut self, name: &str, args: &Value) -> Result<Value> {
        let folder = args["folder"].as_str().unwrap_or("");
        let mut note = None;
        let mut problems = Vec::new();
        match name {
            "view" => {}
            "check" => {
                self.check(args["force"].as_bool().unwrap_or(false))?;
                // Not while the game runs: that is no problem worth showing on opening.
                if !self.view().running { (note, problems) = self.update_due(); }
            }
            "play" => {
                (note, problems) = self.update_due();
                // With a problem, the player decides: "start" starts the game as it is.
                if problems.is_empty() { self.start()?; }
            }
            "start" => self.start()?,
            "install" => self.install(folder, args["version"].as_str())?,
            "go_back" => {
                let data = serde_json::from_value(args["data"].clone()).map_err(why("Unknown choice"))?;
                self.go_back(folder, args["id"].as_str().unwrap_or(""), data)?
            }
            "remove" => self.remove(folder)?,
            "set_on" => self.set_on(folder, args["on"].as_bool().ok_or("On or off?")?)?,
            "set_auto" => self.set_auto(folder, args["auto"].as_bool())?,
            "set_auto_all" => self.set_auto_all(args["auto"].as_bool().ok_or("On or off?")?)?,
            "confirm" => self.choose(std::path::Path::new(args["path"].as_str().unwrap_or("")))?,
            "install_ue4ss" => self.install_ue4ss()?,
            _ => return Err(format!("Unknown command {name}")),
        }
        let mut view = serde_json::to_value(self.view()).map_err(why("Could not show the mods"))?;
        view["note"] = json!(note);
        view["problems"] = json!(problems);
        Ok(view)
    }

    fn update_due(&mut self) -> (Option<String>, Vec<String>) {
        let (done, failed) = self.auto_update();
        let on_server: Vec<&str> = catalog::MODS.iter().map(|m| (m.name, m.server))
            .filter(|(name, server)| *server && done.iter().any(|d| d == name)).map(|(name, _)| name).collect();
        let mut note = format!("Updated {}.", done.join(", "));
        if !on_server.is_empty() {
            note += &format!(" If you play on a dedicated server, update {} there too.", on_server.join(" and "));
        }
        ((!done.is_empty()).then_some(note), failed)
    }

    fn start(&self) -> Result<()> {
        if self.view().test { return Ok(()); }
        game::start()
    }
}
