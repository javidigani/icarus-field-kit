//! Turning a mod on and off.
//!
//! UE4SS 4.0.0 starts a mod when mods.txt says 1 OR when its folder holds enabled.txt, so "off"
//! has to clear both. Only the mod's own line in mods.txt is ever changed.
use crate::{why, Result};
use std::{fs, path::Path};

fn line_mod(line: &str) -> Option<(String, bool)> {
    if line.contains(';') { return None; }
    let (name, value) = line.split_once(':')?;
    Some((name.trim().trim_start_matches('\u{feff}').to_string(), value.trim().starts_with('1')))
}

pub fn is_on(mods: &Path, folder: &str) -> bool {
    mods.join(folder).join("enabled.txt").exists()
        || fs::read_to_string(mods.join("mods.txt")).unwrap_or_default()
            .lines().filter_map(line_mod).any(|(name, on)| on && name == folder)
}

pub fn set(mods: &Path, folder: &str, on: bool) -> Result<()> {
    let list = mods.join("mods.txt");
    if list.exists() {
        let text = fs::read_to_string(&list).map_err(why("Could not read mods.txt"))?;
        let changed: String = text.split_inclusive('\n').map(|line| match line_mod(line) {
            Some((name, was)) if name == folder && was != on => {
                let (left, right) = line.split_once(':').unwrap();
                let digit = right.find(|c: char| !c.is_whitespace()).unwrap_or(0);
                let rest = right.get(digit + 1..).unwrap_or("");
                format!("{left}:{}{}{rest}", &right[..digit], if on { '1' } else { '0' })
            }
            _ => line.to_string(),
        }).collect();
        if changed != text {
            let new = mods.join("mods.txt.new");
            fs::write(&new, changed).map_err(why("Could not write mods.txt"))?;
            fs::rename(&new, &list).map_err(why("Could not write mods.txt"))?;
        }
    }
    let flag = mods.join(folder).join("enabled.txt");
    if on && !flag.exists() {
        fs::write(&flag, "").map_err(why("Could not turn the mod on"))?;
    } else if !on && flag.exists() {
        fs::remove_file(&flag).map_err(why("Could not turn the mod off"))?;
    }
    Ok(())
}
