# Icarus Field Kit

A small Windows app for the Steam game **Icarus** that turns our [UE4SS](https://github.com/UE4SS-RE/RE-UE4SS) mods on and off, and keeps them up to date.

## Install

1. Download [IcarusFieldKit-Setup.exe](https://github.com/javidigani/icarus-field-kit/releases/latest/download/IcarusFieldKit-Setup.exe) and run it. Windows may warn about an unknown publisher, because the app isn't signed: choose **More info**, then **Run anyway**.
2. Open **Icarus Field Kit** from the Start menu.

It installs for your Windows account only, so it doesn't ask for administrator rights. To remove it, use **Settings > Apps > Installed apps**. Your mods stay in the game, so turn them off in the manager first if you don't want them any more.

Until version 1.6 this app was called Icarus Vanilla+ Mod Manager. An installed copy updates itself to the new name and keeps your settings.

If you had the version from the zip, run the setup file and then delete the folder you extracted. Your settings carry over. If you'd rather not install anything, the [latest release](https://github.com/javidigani/icarus-field-kit/releases/latest) also has a zip with the same app: extract it into a folder of its own and open `Icarus Field Kit.exe`.

## What it does

- Welcomes you the first time with what the mods are for, and shows what changed after each update of the manager.
- Searches for Icarus the first time, and asks you to confirm the folder or choose it yourself.
- Updates itself whenever it opens, from this repo's newest release. If a new version comes out while it is open, a button restarts it to update.
- Groups the mods that work well together.
- Installs UE4SS 4.0.0 if no mod loader is there.
- Checks for updates of the mods when it opens, and when you press **Check for updates**.
- Shows what each mod does in a simulation you can try before you turn it on. It works offline.
- Turns single mods on and off. The first time you turn one on, it is installed. This also works while Icarus runs. Restart the game after making changes.
- Updates mods by itself or by hand, for all mods or per mod. By itself means whenever the manager opens, checks for updates or starts the game, while Icarus is closed. Copies you installed by hand are updated too, and kept as a backup.
- Lists test versions if you switch on **Show test versions**, for everything or per mod. They are only installed when you pick one, for the manager itself too. Going back from one to a published version brings back the saved files from before the test.
- Goes back to an earlier published version. Your saved files stay.
- With automatic updates, a mod on a test version or an older one moves on as soon as a newer release comes out. Until then it stays where you put it.
- Shows the release notes of each mod and of the manager.

It updates mods and changes versions only while Icarus is closed. It only changes our mods' folders, their saved files and their lines in `mods.txt`. It leaves other mods and an existing UE4SS alone.

## What we count

- **Openings by country.** When the app opens, it gets [the list of newest versions](https://github.com/javidigani/icarus-field-kit/releases/tag/version-list) through a small service of ours on Cloudflare. That adds one to the day's total for the country the request came from, such as "January 2, Germany, 14".
- **Downloads.** A few times a day, we save GitHub's public download totals of the app and the mods.

We save only these totals. We don't save or log IP addresses, and the app doesn't send who you are, which mods you have or how you play. As with any website, Cloudflare and GitHub see your IP address when they answer. Cloudflare works out the country from it.

If our service doesn't answer, the app gets the list straight from GitHub.

## Where things are

| Path | What it is |
| --- | --- |
| `ue4ss\Mods\<Mod>\mod-manager.json` | The installed version and the files that came with it |
| `ue4ss\IcarusFieldKit\backups` | Copies from before each change: the last 5 per mod, and every copy that was installed by hand. They are for getting files back by hand; the app doesn't offer them |
| `%LOCALAPPDATA%\io.github.javidigani.icarus-field-kit` | The manager's own settings |

The mods had other folder names before, `IcarusVanillaPlus_<Mod>` the latest. A copy under an old name moves to a backup when it is updated, and its saved files get the new name. Going back to a version from before brings the old folder name back, with the saved files. Backups made under `ue4ss\IcarusVanillaPlus` move to the new folder.

## What a mod's release needs

- A tag such as `v1.2.0`. Drafts are ignored. A version such as `v1.3.0-test.1`, or any pre-release, only shows for players who show test versions, and is never installed by itself.
- An experimental mod stays at major version 0, such as `v0.1.0`. It sits under "Experiments", also only for those players. With `v1.0.0` it becomes a standard mod and moves to its own group.
- Release notes with a `## Changes` section. The app shows only that section, or without one everything except `## Install`, `## Status` and `## SHA-256`.
- One zip whose name starts with the mod's folder name, today's or an earlier one. It holds that folder, and may have files such as `LICENSE` beside it.

GitHub adds the SHA-256 checksum itself. A download that doesn't match it is not installed. The list of mods is in `core/src/catalog.rs`.

## Releasing the manager

1. Raise `version` in `Cargo.toml`, replace the text in `RELEASE_NOTES.md`, and merge that to main. The app shows those notes once after the update, so sum up what players notice in one to three short points, not change by change. Leave out checksums, install steps and test results. Versions are major.minor.revision: major when something players have stops working, minor for new features, revision for fixes only.
2. On GitHub, open **Actions > Release** and press **Run workflow**. It builds the installer and the zip, checks both and publishes them right away. Copies that are already out there update themselves the next time they open. They do that from the zip, installed ones too, so a release always needs both files. A 1.6 release also has the zip as `IcarusVanillaPlus-v1.6.x.zip`, because the app looks for that name up to 1.5.1.

To let testers try a version first, press **Run workflow** with **Test version** ticked, on any branch. It publishes a pre-release such as `1.5.0-test.1`, which testers with **Show test versions** on install from the manager's release notes.

Players' copies can only see releases while this repo is public.

## The list of newest versions

`versions.json`, on the release `version-list`, holds the releases of the app and every mod, so opening the app takes one request instead of one per repo. GitHub allows only 60 of those an hour. Without the list, and for **Check for updates**, the app asks each repo.

The **Version list** workflow renews it every hour, and after each release of the manager. After a mod's release, run it from the Actions tab, or players who open the app get the mod's update up to an hour or so later. GitHub stops the hourly runs when this repo has had no activity for 60 days.

An outdated list is renamed instead of deleted, because its download count goes with it. All counts on that release together are a second measure of how often the app is opened, without countries.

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
cargo build --release -p icarus-field-kit --target x86_64-pc-windows-gnu
```

`npx @tauri-apps/cli@2 build --bundles nsis` makes the installer. An app built on Linux needs `WebView2Loader.dll` next to the exe. The GitHub builds don't. On every pull request, GitHub runs the tests on Windows, installs the real app, uses it in a test kit, its update of itself included, and uninstalls it. It also updates a real 1.5.1 to the new name. `icarus-field-kit.exe --test <test kit>` works on the kit's pretend Icarus folder and pretend releases.

| Folder | What it does |
| --- | --- |
| `core/` | All file and network work, with its tests |
| `app/` | The Windows app around it, built with Tauri, and the installer's pictures and extra steps |
| `ui/` | The window. Its pictures are small copies of the repo images, made by `tools/make_images.py` |
| `sims/` | The mods' simulations |
| `tools/`, `tests/` | The test kit and the window test |

The fonts in `ui/fonts` are Oxanium and Saira, under the SIL Open Font License. `ui/lib/marked.js` is [marked](https://github.com/markedjs/marked), under the MIT License. It reads the Markdown in release notes.

## License

Apache License 2.0, see [LICENSE](LICENSE). It does not cover the fonts and marked, which have their own licenses above.
