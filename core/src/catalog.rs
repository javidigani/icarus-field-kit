//! The mods this manager knows about.
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct ModInfo {
    pub folder: &'static str,
    /// The folder's names in versions from before the mods were renamed, the latest first.
    #[serde(skip)]
    pub old_folders: &'static [&'static str],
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

impl ModInfo {
    /// Every name the folder has had, today's first.
    pub fn names(&self) -> Vec<&'static str> { [&[self.folder], self.old_folders].concat() }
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
        folders: &["IcarusFieldKit_BoxSorting", "IcarusFieldKit_BenchFetch"] },
    Group { name: "Find your way",
        together: "The cairns you name for Cairn Atlas can show on the Minimap too.",
        folders: &["IcarusFieldKit_Minimap", "IcarusFieldKit_CairnAtlas"] },
    Group { name: "Pick up where you left off",
        together: "See what needs you, find out why the power or water ran short, and put the rest on your to-do list.",
        folders: &["IcarusFieldKit_UpkeepBoard", "IcarusFieldKit_NetworkGraph", "IcarusFieldKit_OrbitalNotepad"] },
    Group { name: "All at a glance",
        together: "The Icon Bar works with every mod above and shows which ones are running.",
        folders: &["IcarusFieldKit_ModBar"] },
];

pub const OWNER: &str = "javidigani";

pub const MODS: &[ModInfo] = &[
    ModInfo { folder: "IcarusFieldKit_BoxSorting", old_folders: &["IcarusVanillaPlus_BoxSorting", "IcarusDumpBox"],
        repo: "icarus-field-kit-box-sorting", name: "Box Sorting", key: "",
        about: "Label your boxes, drop your loot in one, and it sorts itself into the right ones.", server: true,
        simulation: include_str!("../../sims/IcarusFieldKit_BoxSorting.html") },
    ModInfo { folder: "IcarusFieldKit_BenchFetch", old_folders: &["IcarusVanillaPlus_BenchFetch", "IcarusBenchFetch"],
        repo: "icarus-field-kit-bench-fetch", name: "Bench Fetch", key: "",
        about: "Craft and repair with what's in nearby boxes. One click brings over only what's missing.", server: false,
        simulation: include_str!("../../sims/IcarusFieldKit_BenchFetch.html") },
    ModInfo { folder: "IcarusFieldKit_Minimap", old_folders: &["IcarusVanillaPlus_Minimap", "IcarusMinimapBridge"],
        repo: "icarus-field-kit-minimap", name: "Minimap", key: "F2",
        about: "Your position, teammates, tames and nearby buildings on screen while you play.", server: false,
        simulation: include_str!("../../sims/IcarusFieldKit_Minimap.html") },
    ModInfo { folder: "IcarusFieldKit_CairnAtlas", old_folders: &["IcarusVanillaPlus_CairnAtlas", "IcarusCairnAtlas"],
        repo: "icarus-field-kit-cairn-atlas", name: "Cairn Atlas", key: "F2",
        about: "The cairns you name, as markers on a full map.", server: false,
        simulation: include_str!("../../sims/IcarusFieldKit_CairnAtlas.html") },
    ModInfo { folder: "IcarusFieldKit_UpkeepBoard", old_folders: &["IcarusVanillaPlus_UpkeepBoard", "IcarusUpkeepBoard"],
        repo: "icarus-field-kit-upkeep-board", name: "Upkeep Board", key: "F2",
        about: "Tames that need care, stopped machines, low fuel and worn things, with where to find them.", server: false,
        simulation: include_str!("../../sims/IcarusFieldKit_UpkeepBoard.html") },
    ModInfo { folder: "IcarusFieldKit_NetworkGraph", old_folders: &["IcarusVanillaPlus_NetworkGraph", "IcarusNetworkGraph"],
        repo: "icarus-field-kit-network-graph", name: "Network Graph", key: "F2",
        about: "Nearby power and water as a graph of what feeds what.", server: false,
        simulation: include_str!("../../sims/IcarusFieldKit_NetworkGraph.html") },
    ModInfo { folder: "IcarusFieldKit_OrbitalNotepad", old_folders: &["IcarusVanillaPlus_OrbitalNotepad", "IcarusOrbitalNotepad"],
        repo: "icarus-field-kit-orbital-notepad", name: "Orbital Notepad", key: "F2",
        about: "A to-do list on your screen while you play, with tasks just for you or for everyone on the server.", server: true,
        simulation: include_str!("../../sims/IcarusFieldKit_OrbitalNotepad.html") },
    ModInfo { folder: "IcarusFieldKit_ModBar", old_folders: &["IcarusVanillaPlus_ModBar"],
        repo: "icarus-field-kit-mod-bar", name: "Icon Bar", key: "",
        about: "A faint row of icons at the top of your screen, one for each Field Kit mod that is running.", server: false,
        simulation: include_str!("../../sims/IcarusFieldKit_ModBar.html") },
];

pub fn find(folder: &str) -> Option<&'static ModInfo> {
    MODS.iter().find(|m| m.folder == folder)
}

/// The manager itself, among the same owner's repos.
pub const OWN_REPO: &str = "icarus-field-kit";
pub const OWN_ZIP: &str = "IcarusFieldKit";
/// Before 1.6.0 this was the "Icarus Vanilla+ Mod Manager".
pub const OLD_OWN_ZIP: &str = "IcarusVanillaPlus";
pub const OLD_PRODUCT: &str = "Icarus Vanilla+ Mod Manager";
pub const OLD_IDENTIFIER: &str = "io.github.javidigani.icarus-vanilla-plus-mod-manager";
