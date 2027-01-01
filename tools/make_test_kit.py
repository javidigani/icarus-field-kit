"""Builds a folder to try the manager in: a pretend Icarus folder and pretend releases.

python3 tools/make_test_kit.py <folder with the mod repos> <UE4SS_v4.0.0.zip> <output folder> [<newer app.exe> <its version> [<its setup.exe>]]

Release 1.1.0 holds the real mod as it was in v1.0.0, under its earlier name. Release 1.2.0 holds the one
from the repo's field-kit branch, or from main once that is merged.
With a newer app, the kit also has a pretend release of the manager, to try how it updates itself.
With its setup file too, that release also has what the Icarus Vanilla+ Mod Manager looks for. The
version numbers are made up and nothing is published.
"""
import hashlib, io, json, pathlib, shutil, subprocess, sys, zipfile

MODS = {
    "minimap": "IcarusFieldKit_Minimap",
    "cairn-atlas": "IcarusFieldKit_CairnAtlas",
    "box-sorting": "IcarusFieldKit_BoxSorting",
    "orbital-notepad": "IcarusFieldKit_OrbitalNotepad",
    "upkeep-board": "IcarusFieldKit_UpkeepBoard",
    "network-graph": "IcarusFieldKit_NetworkGraph",
    "bench-fetch": "IcarusFieldKit_BenchFetch",
    "mod-bar": "IcarusFieldKit_ModBar",
}
# The last box sorting under its old folder name, for the copy that was installed by hand.
OLD_BOX = ("953e2dd37ce3ab0382fb8d6fb0e3a860b18c3043", "IcarusDumpBox")

# Made-up release notes, with the Markdown that real ones use.
NOTES = """A pretend release of the kit.

## Changes

### Fixed

- One thing for **labels** &amp; lists
- Another thing, see the [README](https://github.com/javidigani/icarus-field-kit#readme)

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
        branch = "origin/field-kit" if has(repos / name, "origin/field-kit") else "origin/main"
        # The icon bar stands in for an experimental mod, and the network graph has a test version.
        versions = ("0.2.0", "0.1.0") if name.endswith("mod-bar") else ("1.3.0-test.1", "1.2.0", "1.1.0") if name.endswith("network-graph") else ("1.2.0", "1.1.0")
        for version in versions:
            before = version in ("1.1.0", "0.1.0")
            inside = folder.replace("IcarusFieldKit", "IcarusVanillaPlus") if before else folder
            data, file = branch_zip(repos / name, "v1.0.0" if before else branch, inside), f"{inside}-v{version}.zip"
            (releases / file).write_bytes(data)
            listed.append({"tag_name": f"v{version}", "published_at": "2026-12-29T00:00:00Z", "body": NOTES,
                           "assets": [{"name": file, "browser_download_url": file,
                                       "digest": "sha256:" + hashlib.sha256(data).hexdigest()}]})
        (releases / f"icarus-field-kit-{name}.json").write_text(json.dumps(listed, indent=1))
    if len(sys.argv) > 5:
        app, version = pathlib.Path(sys.argv[4]), sys.argv[5]
        file = releases / f"IcarusFieldKit-v{version}.zip"
        with zipfile.ZipFile(file, "w", zipfile.ZIP_DEFLATED) as z:
            for part in [app, *app.parent.glob("WebView2Loader.dll")]:
                z.write(part, part.name)
        files, repos_of_it = [file], ["icarus-field-kit"]
        if len(sys.argv) > 6:
            files += [releases / "IcarusFieldKit-Setup.exe", releases / f"IcarusVanillaPlus-v{version}.zip"]
            shutil.copy(sys.argv[6], files[1])
            shutil.copy(file, files[2])
            repos_of_it.append("icarus-vanilla-plus-mod-manager")
        listed = [{"tag_name": f"v{version}", "assets": [{"name": f.name, "browser_download_url": f.name,
                   "digest": "sha256:" + hashlib.sha256(f.read_bytes()).hexdigest()} for f in files]}]
        for repo in repos_of_it:
            (releases / f"{repo}.json").write_text(json.dumps(listed))
    # UE4SS, and one mod installed by hand with labels in its own folder, as on a PC that had it before.
    with zipfile.ZipFile(ue4ss) as z:
        z.extractall(win64)
    with zipfile.ZipFile(io.BytesIO(branch_zip(repos / "box-sorting", *OLD_BOX))) as z:
        z.extractall(win64 / "ue4ss/Mods")
    (win64 / "ue4ss/Mods/IcarusDumpBox/boxes_TEST.txt").write_bytes(b"made-up labels\n")


main()
