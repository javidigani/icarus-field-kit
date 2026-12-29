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
    /// One self-contained page that shows what the mod does.
    #[serde(skip)]
    pub simulation: &'static str,
}

pub const OWNER: &str = "javidigani";

pub const MODS: &[ModInfo] = &[
    ModInfo { folder: "IcarusMinimapBridge", repo: "icarus-minimap", name: "Minimap", key: "F8",
        about: "Your position, teammates, tames and nearby buildings on screen while you play.", server: false,
        simulation: include_str!("../../sims/IcarusMinimapBridge.html") },
    ModInfo { folder: "IcarusCairnAtlas", repo: "icarus-cairn-atlas", name: "Cairn Atlas", key: "F5",
        about: "The cairns you name, as markers on a full map.", server: false,
        simulation: include_str!("../../sims/IcarusCairnAtlas.html") },
    ModInfo { folder: "IcarusDumpBox", repo: "icarus-box-sorting", name: "Box Sorting", key: "",
        about: "Label your boxes, drop your loot in one, and it sorts itself into the right ones.", server: true,
        simulation: include_str!("../../sims/IcarusDumpBox.html") },
    ModInfo { folder: "IcarusBenchFetch", repo: "icarus-bench-fetch", name: "Bench Fetch", key: "",
        about: "Craft and repair with what's in nearby boxes. One click brings over only what's missing.", server: false,
        simulation: include_str!("../../sims/IcarusBenchFetch.html") },
    ModInfo { folder: "IcarusOrbitalNotepad", repo: "icarus-orbital-notepad", name: "Orbital Notepad", key: "",
        about: "A shared to-do list, opened from the Orbital Exchange.", server: true,
        simulation: include_str!("../../sims/IcarusOrbitalNotepad.html") },
    ModInfo { folder: "IcarusUpkeepBoard", repo: "icarus-upkeep-board", name: "Upkeep Board", key: "F2",
        about: "Hungry animals, empty troughs, ripe crops and stopped drills near you.", server: false,
        simulation: include_str!("../../sims/IcarusUpkeepBoard.html") },
    ModInfo { folder: "IcarusNetworkGraph", repo: "icarus-network-graph", name: "Network Graph", key: "F4",
        about: "Nearby power and water as a graph of what feeds what.", server: false,
        simulation: include_str!("../../sims/IcarusNetworkGraph.html") },
];

pub fn find(folder: &str) -> Option<&'static ModInfo> {
    MODS.iter().find(|m| m.folder == folder)
}
