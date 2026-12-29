# Icarus Vanilla+ Mod Manager

A small Windows app for the Steam game **Icarus** that turns our [UE4SS](https://github.com/UE4SS-RE/RE-UE4SS) mods on and off, and keeps them up to date.

**Download:** get `IcarusVanillaPlus-v<version>.zip` from the [latest release](https://github.com/javidigani/icarus-vanilla-plus-mod-manager/releases/latest), extract it into a folder of its own and open `Icarus Vanilla+ Mod Manager.exe`. Windows may warn about an unknown publisher, because the app isn't signed: choose **More info**, then **Run anyway**.

- Searches for Icarus the first time, and asks you to confirm the folder or choose it yourself.
- Updates itself whenever it opens, from this repo's newest release.
- Groups the mods that work well together.
- Installs UE4SS 4.0.0 if no mod loader is there.
- Checks each mod's GitHub releases when it opens, and when you press **Check for updates**.
- Shows what each mod does in a simulation you can try before you turn it on. It works offline.
- Turns single mods on and off. The first time you turn one on, it is installed.
- Updates by itself or by hand, for all mods or per mod.
- Goes back to an earlier version, with the saved files from then or the ones you have now.

It changes files only while Icarus is closed, and only our mods' folders, their saved files and their lines in `mods.txt`. It leaves other mods and an existing UE4SS alone.

## Where things are

| Path | What it is |
| --- | --- |
| `ue4ss\Mods\<Mod>\mod-manager.json` | The installed version and the files that came with it |
| `ue4ss\IcarusVanillaPlus\backups` | Copies from before each change: the last 5 per mod, and every copy that was installed by hand |
| `%LOCALAPPDATA%\io.github.javidigani.icarus-vanilla-plus-mod-manager` | The manager's own settings |

The mods had other folder names before. A copy under an old name moves to a backup when it is updated, and its saved files get the new name.

## What a mod's release needs

- A tag such as `v0.1.0`. Drafts are ignored, and pre-releases are only installed when picked.
- One zip whose name starts with the mod's folder name. It holds that folder, and may have files such as `LICENSE` beside it.

GitHub adds the SHA-256 checksum itself. A download that doesn't match it is not installed. The list of mods is in `core/src/catalog.rs`.

## Releasing the manager

1. Raise `version` in `Cargo.toml` and merge that to main.
2. On GitHub, open **Actions > Release** and press **Run workflow**. It builds the app and makes a draft release.
3. Open the draft under **Releases** and publish it. Copies that are already out there update themselves the next time they open.

Players' copies can only see releases while this repo is public.

## Simulations

`sims/<Mod folder>.html` is a copy of `docs/simulation.html` in the mod's own repo, and is built into the app. Each is one file that explains itself, fits 960 x 600 without scrolling and loads nothing from outside. The app shows it in a locked-down frame that can't reach the network or the app (`app/simulation-csp.txt`).

## Build and test

```
cargo test -p manager-core
cargo test -p manager-core -- --ignored          # downloads the real UE4SS

python3 tools/make_test_kit.py <mod repos> <UE4SS_v4.0.0.zip> kit
cargo build -p manager-core --example bridge
node tests/window.js kit shots                   # needs Playwright

rustup target add x86_64-pc-windows-gnu          # on Linux, with mingw-w64
cargo build --release -p icarus-vanilla-plus-mod-manager --target x86_64-pc-windows-gnu
```

A build made on Linux needs `WebView2Loader.dll` next to the exe. The GitHub builds don't. On every pull request, GitHub runs the tests on Windows, and uses the real app in a test kit, its update of itself included. `icarus-vanilla-plus-mod-manager.exe --test <test kit>` works on the kit's pretend Icarus folder and pretend releases.

| Folder | What it does |
| --- | --- |
| `core/` | All file and network work, with its tests |
| `app/` | The Windows app around it, built with Tauri |
| `ui/` | The window. Its pictures are small copies of the repo images, made by `tools/make_images.py` |
| `sims/` | The mods' simulations |
| `tools/`, `tests/` | The test kit and the window test |

The fonts in `ui/fonts` are Oxanium and Saira, under the SIL Open Font License.

## License

Apache License 2.0, see [LICENSE](LICENSE). It does not cover the fonts, which have their own license above.
