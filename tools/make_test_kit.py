"""Builds a folder to try the manager in: a pretend Icarus folder and pretend releases.

python3 tools/make_test_kit.py <folder with the mod repos> <UE4SS_v4.0.0.zip> <output folder> [<newer app.exe> <its version>]

Releases 1.1.0 and 1.2.0 both hold the real mod, from the repo's vanilla-plus-names branch, or from
main once that is merged.
With a newer app, the kit also has a pretend release of the manager, to try how it updates itself. The version numbers are made up and nothing is published.
"""
import hashlib, io, json, pathlib, shutil, subprocess, sys, zipfile

MODS = {
    "minimap": "IcarusVanillaPlus_Minimap",
    "cairn-atlas": "IcarusVanillaPlus_CairnAtlas",
    "box-sorting": "IcarusVanillaPlus_BoxSorting",
    "orbital-notepad": "IcarusVanillaPlus_OrbitalNotepad",
    "upkeep-board": "IcarusVanillaPlus_UpkeepBoard",
    "network-graph": "IcarusVanillaPlus_NetworkGraph",
    "bench-fetch": "IcarusVanillaPlus_BenchFetch",
    "mod-bar": "IcarusVanillaPlus_ModBar",
}
# The last box sorting under its old folder name, for the copy that was installed by hand.
OLD_BOX = ("953e2dd37ce3ab0382fb8d6fb0e3a860b18c3043", "IcarusDumpBox")

# Made-up release notes, with the Markdown that real ones use.
NOTES = """A pretend release of the kit.

## Changes

### Fixed

- One thing for **labels** &amp; lists
- Another thing, see the [README](https://github.com/javidigani/icarus-vanilla-plus-mod-manager#readme)

Extract it into `Mods\\`.<!-- not shown --><img src="x" onerror="alert(1)">

| File | Size |
| --- | --- |
| a.zip | 1 KB |

```
0123  a.zip
```

## Install

By hand.

## SHA-256

ffff
"""


def branch_zip(repo, branch, folder):
    return subprocess.run(["git", "-C", str(repo), "archive", "--format=zip", branch, folder, "LICENSE"],
                          check=True, capture_output=True).stdout


def has(repo, branch):
    return subprocess.run(["git", "-C", str(repo), "rev-parse", "-q", "--verify", branch], capture_output=True).returncode == 0


def main():
    repos, ue4ss, out = (pathlib.Path(a) for a in sys.argv[1:4])
    if out.exists():
        sys.exit(f"{out} already exists")
    releases, win64 = out / "releases", out / "Icarus/Icarus/Binaries/Win64"
    releases.mkdir(parents=True)
    win64.mkdir(parents=True)
    (win64 / "Icarus-Win64-Shipping.exe").write_text("Not the game. It marks this pretend folder as Icarus.\n")
    shutil.copy(ue4ss, releases)
    for name, folder in MODS.items():
        listed = []
        branch = "origin/vanilla-plus-names" if has(repos / name, "origin/vanilla-plus-names") else "origin/main"
        # The icon bar stands in for an experimental mod, and the network graph has a test version.
        versions = ("0.2.0", "0.1.0") if name.endswith("mod-bar") else ("1.3.0-test.1", "1.2.0", "1.1.0") if name.endswith("network-graph") else ("1.2.0", "1.1.0")
        for version in versions:
            data, file = branch_zip(repos / name, branch, folder), f"{folder}-v{version}.zip"
            (releases / file).write_bytes(data)
            listed.append({"tag_name": f"v{version}", "published_at": "2026-12-29T00:00:00Z", "body": NOTES,
                           "assets": [{"name": file, "browser_download_url": file,
                                       "digest": "sha256:" + hashlib.sha256(data).hexdigest()}]})
        (releases / f"icarus-vanilla-plus-{name}.json").write_text(json.dumps(listed, indent=1))
    if len(sys.argv) > 5:
        app, version = pathlib.Path(sys.argv[4]), sys.argv[5]
        file = releases / f"IcarusVanillaPlus-v{version}.zip"
        with zipfile.ZipFile(file, "w", zipfile.ZIP_DEFLATED) as z:
            for part in [app, *app.parent.glob("WebView2Loader.dll")]:
                z.write(part, part.name)
        (releases / "icarus-vanilla-plus-mod-manager.json").write_text(json.dumps([{
            "tag_name": f"v{version}", "assets": [{"name": file.name, "browser_download_url": file.name,
                                                    "digest": "sha256:" + hashlib.sha256(file.read_bytes()).hexdigest()}]}]))
    # UE4SS, and one mod installed by hand with labels in its own folder, as on a PC that had it before.
    with zipfile.ZipFile(ue4ss) as z:
        z.extractall(win64)
    with zipfile.ZipFile(io.BytesIO(branch_zip(repos / "box-sorting", *OLD_BOX))) as z:
        z.extractall(win64 / "ue4ss/Mods")
    (win64 / "ue4ss/Mods/IcarusDumpBox/boxes_TEST.txt").write_bytes(b"made-up labels\n")


main()
