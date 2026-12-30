//! The mods this manager knows about.
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct ModInfo {
    pub folder: &'static str,
    /// The folder's name in versions from before the mods were renamed, or "".
    #[serde(skip)]
    pub old_folder: &'static str,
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

/// Mods that work well together, in the order they are shown.
#[derive(Clone, Debug, Serialize)]
pub struct Group {
    pub name: &'static str,
    pub together: &'static str,
    pub folders: &'static [&'static str],
}

pub const GROUPS: &[Group] = &[
    Group { name: "Find your things",
        together: "Box Sorting puts your loot in the right boxes, and Bench Fetch crafts straight from them.",
        folders: &["IcarusVanillaPlus_BoxSorting", "IcarusVanillaPlus_BenchFetch"] },
    Group { name: "Find your way",
        together: "The cairns you name for Cairn Atlas can show on the Minimap too.",
        folders: &["IcarusVanillaPlus_Minimap", "IcarusVanillaPlus_CairnAtlas"] },
    Group { name: "Pick up where you left off",
        together: "See what needs you, find out why the power or water ran short, and put the rest on your to-do list.",
        folders: &["IcarusVanillaPlus_UpkeepBoard", "IcarusVanillaPlus_NetworkGraph", "IcarusVanillaPlus_OrbitalNotepad"] },
    Group { name: "All at a glance",
        together: "The Icon Bar works with every mod above and shows which ones are running.",
        folders: &["IcarusVanillaPlus_ModBar"] },
];

pub const OWNER: &str = "javidigani";

pub const MODS: &[ModInfo] = &[
    ModInfo { folder: "IcarusVanillaPlus_BoxSorting", old_folder: "IcarusDumpBox",
        repo: "icarus-vanilla-plus-box-sorting", name: "Box Sorting", key: "",
        about: "Label your boxes, drop your loot in one, and it sorts itself into the right ones.", server: true,
        simulation: include_str!("../../sims/IcarusVanillaPlus_BoxSorting.html") },
    ModInfo { folder: "IcarusVanillaPlus_BenchFetch", old_folder: "IcarusBenchFetch",
        repo: "icarus-vanilla-plus-bench-fetch", name: "Bench Fetch", key: "",
        about: "Craft and repair with what's in nearby boxes. One click brings over only what's missing.", server: false,
        simulation: include_str!("../../sims/IcarusVanillaPlus_BenchFetch.html") },
    ModInfo { folder: "IcarusVanillaPlus_Minimap", old_folder: "IcarusMinimapBridge",
        repo: "icarus-vanilla-plus-minimap", name: "Minimap", key: "F2",
        about: "Your position, teammates, tames and nearby buildings on screen while you play.", server: false,
        simulation: include_str!("../../sims/IcarusVanillaPlus_Minimap.html") },
    ModInfo { folder: "IcarusVanillaPlus_CairnAtlas", old_folder: "IcarusCairnAtlas",
        repo: "icarus-vanilla-plus-cairn-atlas", name: "Cairn Atlas", key: "F2",
        about: "The cairns you name, as markers on a full map.", server: false,
        simulation: include_str!("../../sims/IcarusVanillaPlus_CairnAtlas.html") },
    ModInfo { folder: "IcarusVanillaPlus_UpkeepBoard", old_folder: "IcarusUpkeepBoard",
        repo: "icarus-vanilla-plus-upkeep-board", name: "Upkeep Board", key: "F2",
        about: "Tames that need care, stopped machines, low fuel and worn things, with where to find them.", server: false,
        simulation: include_str!("../../sims/IcarusVanillaPlus_UpkeepBoard.html") },
    ModInfo { folder: "IcarusVanillaPlus_NetworkGraph", old_folder: "IcarusNetworkGraph",
        repo: "icarus-vanilla-plus-network-graph", name: "Network Graph", key: "F2",
        about: "Nearby power and water as a graph of what feeds what.", server: false,
        simulation: include_str!("../../sims/IcarusVanillaPlus_NetworkGraph.html") },
    ModInfo { folder: "IcarusVanillaPlus_OrbitalNotepad", old_folder: "IcarusOrbitalNotepad",
        repo: "icarus-vanilla-plus-orbital-notepad", name: "Orbital Notepad", key: "F2",
        about: "A to-do list on your screen while you play, with tasks just for you or for everyone on the server.", server: true,
        simulation: include_str!("../../sims/IcarusVanillaPlus_OrbitalNotepad.html") },
    ModInfo { folder: "IcarusVanillaPlus_ModBar", old_folder: "",
        repo: "icarus-vanilla-plus-mod-bar", name: "Icon Bar", key: "",
        about: "A faint row of icons at the top of your screen, one for each Vanilla+ mod that is running.", server: false,
        simulation: include_str!("../../sims/IcarusVanillaPlus_ModBar.html") },
];

pub fn find(folder: &str) -> Option<&'static ModInfo> {
    MODS.iter().find(|m| m.folder == folder)
}

/// The manager itself, among the same owner's repos.
pub const OWN_REPO: &str = "icarus-vanilla-plus-mod-manager";
pub const OWN_ZIP: &str = "IcarusVanillaPlus";
