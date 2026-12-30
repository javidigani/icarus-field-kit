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
            "look_again" => (note, problems) = self.update_unless_running(),
            "check" => {
                self.check()?;
                (note, problems) = self.update_unless_running();
            }
            "play" => {
                (note, problems) = self.update_due();
                // With a problem, the player decides: "start" starts the game as it is.
                if problems.is_empty() { self.start()?; }
            }
            "start" => self.start()?,
            "install" => self.install(folder, args["version"].as_str())?,
            "set_on" => self.set_on(folder, args["on"].as_bool().ok_or("On or off?")?)?,
            "set_auto" => {
                self.set_auto(folder, args["auto"].as_bool())?;
                (note, problems) = self.update_unless_running();
            }
            "set_auto_all" => {
                self.set_auto_all(args["auto"].as_bool().ok_or("On or off?")?)?;
                (note, problems) = self.update_unless_running();
            }
            "set_tests" => {
                self.set_tests(folder, args["tests"].as_bool())?;
                (note, problems) = self.update_unless_running();
            }
            "set_tests_all" => {
                self.set_tests_all(args["tests"].as_bool().ok_or("On or off?")?)?;
                (note, problems) = self.update_unless_running();
            }
            "confirm" => self.choose(std::path::Path::new(args["path"].as_str().unwrap_or("")))?,
            "seen" => self.seen()?,
            "open" => self.open(args["url"].as_str().unwrap_or(""))?,
            "install_ue4ss" => self.install_ue4ss()?,
            _ => return Err(format!("Unknown command {name}")),
        }
        let mut view = serde_json::to_value(self.view()).map_err(why("Could not show the mods"))?;
        view["note"] = json!(note);
        view["problems"] = json!(problems);
        Ok(view)
    }

    /// While the game runs, the window says that updates wait. That is no problem to report.
    fn update_unless_running(&mut self) -> (Option<String>, Vec<String>) {
        if self.view().running { Default::default() } else { self.update_due() }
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

    /// Opens a link from the release notes in the player's browser.
    fn open(&self, url: &str) -> Result<()> {
        // Nothing but a web address: Windows would also start programs and files this way.
        if !url.starts_with("https://") || url.contains(|c: char| c.is_whitespace() || c.is_control() || "\"'<>\\".contains(c)) {
            return Err("That link can't be opened.".into());
        }
        if self.view().test { return Ok(()); }
        open::that_detached(url).map_err(why("Could not open the link"))
    }

    fn start(&self) -> Result<()> {
        if self.view().test { return Ok(()); }
        game::start()
    }
}
