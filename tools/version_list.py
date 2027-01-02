"""Renews versions.json on the release "version-list", if any repo has a new or changed release.

The app reads that file when it opens, so its download count is the number of openings. This never
downloads it, and renames an outdated one instead of deleting it, to keep its count.
Needs the gh program and GH_TOKEN. With --print, it only shows the new list.
"""
import hashlib, json, pathlib, re, subprocess, sys, tempfile, time

OWNER, APP, TAG, FILE = "javidigani", "icarus-field-kit", "version-list", "versions.json"
CATALOG = pathlib.Path(__file__).parent.parent / "core/src/catalog.rs"
NOTES = ("The Icarus Field Kit app reads this file when it opens, to see which updates there are. There is nothing here to "
         "install: get the app from the [latest release](https://github.com/javidigani/icarus-field-kit/releases/latest).")


def gh(*args):
    return subprocess.run(["gh", *args], check=True, capture_output=True, text=True).stdout


def releases(repo):
    """What the app reads of each release, as GitHub writes it."""
    found = []
    for r in json.loads(gh("api", f"repos/{OWNER}/{repo}/releases?per_page=50")):
        if r["draft"] or r["tag_name"] == TAG:
            continue
        assets = [{k: a[k] for k in ("name", "browser_download_url", "digest")} for a in r["assets"]]
        found.append({k: r[k] for k in ("tag_name", "prerelease", "published_at", "body")} | {"assets": assets})
    return found


def main():
    repos = [APP, *re.findall(r'\brepo: "([^"]+)"', CATALOG.read_text())]
    if len(repos) < 2:
        sys.exit("No mods found in catalog.rs")
    listed = {repo: releases(repo) for repo in repos}
    if empty := [repo for repo, found in listed.items() if not found]:
        print("Without releases:", ", ".join(empty))
    text = json.dumps(listed, ensure_ascii=False, separators=(",", ":"))
    if "--print" in sys.argv:
        return print(text)
    here = f"repos/{OWNER}/{APP}/releases"
    shelf = next((r for r in json.loads(gh("api", f"{here}?per_page=100")) if r["tag_name"] == TAG), None)
    if not shelf:
        gh("release", "create", TAG, "--prerelease", "--latest=false", "--title", "List of newest versions, for the app", "--notes", NOTES)
        shelf = json.loads(gh("api", f"{here}/tags/{TAG}"))
    assets = {a["name"]: a for a in shelf["assets"]}
    old, new = assets.get(FILE), f"new-{FILE}"
    if old and old["digest"] == "sha256:" + hashlib.sha256(text.encode()).hexdigest():
        return print("Nothing new")
    if new in assets:  # an earlier run stopped halfway
        gh("api", "-X", "DELETE", f"{here}/assets/{assets[new]['id']}")
    with tempfile.TemporaryDirectory() as folder:
        file = pathlib.Path(folder) / new
        file.write_text(text)
        gh("release", "upload", TAG, str(file))
    ready = next(a for a in json.loads(gh("api", f"{here}/{shelf['id']}"))["assets"] if a["name"] == new)
    # For a moment there is no list. The app then asks each repo.
    if old:
        gh("api", "-X", "PATCH", f"{here}/assets/{old['id']}", "-f", f"name=until-{time.strftime('%Y%m%d-%H%M%S')}-{FILE}")
    gh("api", "-X", "PATCH", f"{here}/assets/{ready['id']}", "-f", f"name={FILE}")
    print(f"Renewed, {len(text)} characters")


main()
