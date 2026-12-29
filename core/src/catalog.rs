//! The mods this manager knows about.
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct ModInfo {
    pub folder: &'static str,
    pub repo: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub key: &'static str,
    /// The dedicated server needs the mod too, in a matching version.
    pub server: bool,
}

pub const OWNER: &str = "javidigani";

pub const MODS: &[ModInfo] = &[
    ModInfo { folder: "IcarusMinimapBridge", repo: "icarus-minimap", name: "Minimap", key: "F8",
        about: "Your position, teammates, tames and nearby buildings on screen while you play.", server: false },
    ModInfo { folder: "IcarusCairnAtlas", repo: "icarus-cairn-atlas", name: "Cairn Atlas", key: "F5",
        about: "The cairns you name, as markers on a full map.", server: false },
    ModInfo { folder: "IcarusDumpBox", repo: "icarus-box-sorting", name: "Box Sorting", key: "",
        about: "Label your boxes, drop your loot in one, and it sorts itself into the right ones.", server: true },
    ModInfo { folder: "IcarusOrbitalNotepad", repo: "icarus-orbital-notepad", name: "Orbital Notepad", key: "",
        about: "A shared to-do list, opened from the Orbital Exchange.", server: true },
    ModInfo { folder: "IcarusUpkeepBoard", repo: "icarus-upkeep-board", name: "Upkeep Board", key: "F2",
        about: "Hungry animals, empty troughs, ripe crops and stopped drills near you.", server: false },
    ModInfo { folder: "IcarusNetworkGraph", repo: "icarus-network-graph", name: "Network Graph", key: "F4",
        about: "Nearby power and water as a graph of what feeds what.", server: false },
];

pub fn find(folder: &str) -> Option<&'static ModInfo> {
    MODS.iter().find(|m| m.folder == folder)
}
