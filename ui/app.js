// Shows what manager-core reports and sends it the player's choices. No file or network work here.
const $ = id => document.getElementById(id);
let view = null, busy = "", message = null;

// Text always goes in as text, never as HTML: release notes and errors come from outside.
function el(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(props)) {
    if (key.startsWith("on")) node.addEventListener(key.slice(2), value);
    else node[key] = value;
  }
  node.append(...children.filter(c => c !== null && c !== undefined && c !== false));
  return node;
}

async function run(name, args = {}, doing = "Working…") {
  if (busy) return false;
  busy = doing; message = null; draw();
  let ok = true;
  try {
    const answer = await window.__TAURI__.core.invoke("call", { name, args });
    if (answer.restarting) { busy = "Updated. The manager is starting again…"; draw(); return false; }
    view = answer;
    if (view.problems.length) message = { bad: true, text: view.problems.join(" "), startAnyway: name === "play" };
    else if (view.note) message = { text: view.note };
  } catch (error) { ok = false; message = { bad: true, text: String(error) }; }
  busy = ""; draw();
  return ok;
}

// In the player's own browser.
const openLink = url => window.__TAURI__.core.invoke("call", { name: "open", args: { url } })
  .catch(error => { close(); message = { bad: true, text: String(error) }; draw(); });

const isTest = version => version.includes("-");
// "1.3.0-test.2" reads as "1.3.0 test 2".
const named = version => version.replace(/-test\.(\d+)$/, " test $1");

function draw() {
  const lines = [];
  if (busy) lines.push(el("div", { className: "message" }, el("p", {}, busy)));
  if (message) lines.push(el("div", { className: "message " + (message.bad ? "bad" : "good") }, el("p", {}, message.text),
    message.startAnyway && el("button", { onclick: () => run("start") }, "Start anyway"),
    el("button", { onclick: () => { message = null; draw(); } }, "OK")));
  if (view?.test) lines.push(el("div", { className: "message" }, el("p", {}, "Test copy: nothing here touches your real game.")));
  if (view?.icarus && !view.ue4ss) lines.push(el("div", { className: "message" },
    el("p", {}, `The mods need UE4SS ${view.ue4ss_version}, a free mod loader. It adds files next to the game and changes none.`),
    el("button", { className: "go", disabled: !!busy || view.running, onclick: () => run("install_ue4ss", {}, "Installing UE4SS…") }, "Install UE4SS")));
  if (view?.running) lines.push(el("div", { className: "message" }, el("p", {}, view.mods.some(m => m.due) ? "Icarus is running. Restart it after turning mods on or off. Close it to let the updates start." : "Icarus is running. Restart it after turning mods on or off. Close it to change versions."),
    el("button", { disabled: !!busy, onclick: () => run("look_again", {}, "Looking for updates to install…") }, "Look again")));
  $("messages").replaceChildren(...lines);
  if (!view) return;
  document.body.classList.toggle("setup", !view.icarus);
  $("version").textContent = "Version " + named(view.own_version);
  $("own-notes").hidden = !view.own_releases.length;
  $("where").textContent = $("where").title = view.icarus ?? "";
  $("folder").disabled = !!busy;
  $("play").disabled = !!busy || !view.icarus || view.running;
  $("check").disabled = !!busy;
  $("auto-all").checked = view.auto;
  $("auto-all").disabled = !!busy;
  $("tests-all").checked = view.tests;
  $("tests-all").disabled = !!busy;
  $("own").textContent = view.own_update ? "Update ready: " + named(view.own_newest) : (isTest(view.own_version) ? "Test version: " : view.own_newest ? "Latest: " : "Version ") + named(view.own_version);
  $("restart").hidden = !view.own_update;
  $("restart").disabled = !!busy;
  $("own").className = view.own_update ? "new" : view.own_newest ? "fine" : "";
  $("own-test").hidden = !view.own_test;
  $("own-test").textContent = view.own_test ? "Test ready: " + named(view.own_test) : "";
  $("checked").textContent = view.checked_at ? "Checked " + new Date(view.checked_at * 1000).toLocaleString([], { dateStyle: "medium", timeStyle: "medium" }) : "Not checked yet";
  const focus = document.activeElement?.id;
  $("mods").replaceChildren(...(view.icarus ? view.groups.map(group) : [setup()]));
  if (focus) $(focus)?.focus();
  if ($("sim").open) simBar();
}

const isLocked = () => !!busy || view.running || !view.ue4ss;
// A mod is only ever turned on or off. The first time on also installs it.
const canSwitch = m => !busy && view.ue4ss && (m.state !== "none" || !!m.newest);
const turn = (m, on) => run("set_on", { folder: m.folder, on }, m.state === "none" ? `Installing ${m.name}…` : `Turning ${m.name} ${on ? "on" : "off"}…`);

// The first time: is this the right Icarus?
function setup() {
  const found = view.found, choose = text => el("button", { disabled: !!busy, onclick: chooseFolder }, text);
  return el("section", { id: "setup" },
    el("img", { src: "images/mod-manager.jpg", alt: "" }),
    el("h2", {}, found.length > 1 ? "Which of these is your Icarus?" : found.length ? "Is this your Icarus?" : "Where is Icarus installed?"),
    ...found.map(path => el("div", { className: "place" }, el("code", {}, path),
      el("button", { className: "go", disabled: !!busy, onclick: () => use("confirm", { path }) }, "Yes, use this folder"))),
    el("p", {}, found.length ? "If it isn't, choose the folder yourself." : "The search didn't find it. Choose the folder yourself."),
    el("small", {}, "In Steam: right-click Icarus, then Manage, then Browse local files. That is the folder to choose."),
    choose("Choose a folder"));
}

async function use(name, args) {
  if (await run(name, args) && view.icarus && !message) run("check", {}, "Checking for updates…");
}
const chooseFolder = () => use("choose");

function group(g) {
  return el("section", { className: "group" },
    el("header", {}, el("h2", {}, g.name), el("p", {}, g.together)),
    ...g.folders.map(folder => row(view.mods.find(m => m.folder === folder))));
}

function row(m) {
  const locked = isLocked();
  let state, look = "";
  if (m.state === "none") state = m.newest ? "Turn it on to install it" : "No release yet";
  else if (m.held && m.update) state = `Staying here. Update ready: ${named(m.newest)}`;
  else if (m.update) { state = `Update ready: ${named(m.newest)}` + (m.due && view.running ? ". Installs once Icarus is closed" : ""); look = "new"; }
  else if (m.testing) { state = m.experimental ? "Experimental" : "Test version"; look = "new"; }
  else if (m.newest) { state = "Up to date"; look = "fine"; }
  else state = "No release yet";
  return el("div", { className: `mod ${m.state} ${m.on ? "" : "off"}` },
    el("label", { className: "switch", title: m.on ? "On" : "Off" },
      el("input", { type: "checkbox", id: "on-" + m.folder, checked: m.on, disabled: !canSwitch(m), ariaLabel: m.name + " on",
        onchange: e => turn(m, e.target.checked) }), el("span")),
    // For the mouse only: the Simulation button does the same for the keyboard and screen readers.
    el("img", { src: `images/${m.folder}.jpg`, alt: "", title: "Simulation", onclick: () => tryOut(m.folder) }),
    el("div", {},
      el("h3", {}, m.name, m.key && el("span", { className: "tag" }, m.key), m.server && el("span", { className: "tag" }, "also on the server")),
      el("p", { className: "about" }, m.about)),
    el("div", {},
      el("div", { className: "version" }, m.version ? named(m.version) : (m.state === "hand" ? "By hand" : "Not installed")),
      el("div", { className: "state " + look }, state),
      m.test_ready && el("div", {}, el("button", { id: "test-" + m.folder, className: "link new", disabled: !!busy, onclick: () => more(m.folder) }, "Test ready: " + named(m.test_ready))),
      m.releases.length > 0 && el("button", { id: "notes-" + m.folder, className: "link", ariaLabel: "Release notes of " + m.name, onclick: () => releaseNotes(m.name, m.releases, m.version) }, "Release notes")),
    el("div", { className: "actions" },
      m.update && el("button", { className: "go", disabled: locked, onclick: () => update(m) }, "Update"),
      el("button", { id: "try-" + m.folder, onclick: () => tryOut(m.folder) }, "Simulation"),
      el("button", { id: "more-" + m.folder, disabled: !!busy, onclick: () => more(m.folder) }, "Versions")));
}

// The simulation fills the window, with the choice to turn it on right above.
let simFolder = "";

function tryOut(folder) {
  simFolder = folder;
  const name = view.mods.find(m => m.folder === folder).name;
  const frame = el("iframe", { title: name + " simulation", src: "http://sim.localhost/" + folder });
  frame.setAttribute("sandbox", "allow-scripts");
  frame.allow = "focus-without-user-activation"; // simulations with a text box focus it
  frame.onload = () => frame.focus(); // so the mod's key works at once
  $("sim").replaceChildren(el("div", { className: "bar" }), frame);
  simBar();
  if (!$("sim").open) $("sim").showModal();
}

function simBar() {
  const at = view.mods.findIndex(m => m.folder === simFolder), m = view.mods[at], count = view.mods.length;
  const step = by => tryOut(view.mods[(at + by + count) % count].folder);
  const problem = message?.bad ? message.text : "";
  const state = problem || busy || (m.state === "none" && !m.newest ? "No release yet"
    : !view.ue4ss ? "Install UE4SS first" : (m.on ? "On" : "Off") + (view.running ? ". Restart Icarus after a change" : ""));
  $("sim").querySelector(".bar").replaceChildren(
    el("h2", {}, m.name),
    el("span", { className: "state" }, state),
    el("button", { className: m.on ? "" : "go", disabled: !canSwitch(m), onclick: () => turn(m, !m.on) }, m.on ? "Turn off" : "Turn on"),
    el("button", { onclick: () => step(-1) }, "Previous mod"),
    el("button", { onclick: () => step(1) }, "Next mod"),
    el("button", { onclick: () => $("sim").close() }, "Close"));
}
$("sim").onclose = () => { $("sim").replaceChildren(); $("try-" + simFolder)?.focus(); }; // stops the simulation

function show(...content) {
  $("dialog").replaceChildren(...content.filter(c => c)); // like el(), so that "condition && ..." can leave something out
  if (!$("dialog").open) $("dialog").showModal();
}
const close = () => $("dialog").close();
const foot = (...left) => el("div", { className: "foot" }, el("div", {}, ...left), el("button", { onclick: close }, "Close"));

const testTag = r => r.prerelease && el("span", { className: "tag test" }, "test version");

// Only what changed. The rest of a release's text is for GitHub: how to install it, test status, checksum.
function changes(text) {
  const parts = text.split(/^(?=## )/m);
  return parts.find(p => /^## Changes\s/.test(p))?.replace(/^.*\n?/, "").trim()
    || parts.filter(p => !/^## (Install|Status|SHA-256)\s/.test(p)).join("").trim() || "No notes for this version.";
}

function releaseNotes(name, releases, installed, action = () => null) {
  show(el("h2", {}, name + " release notes"),
    ...releases.map((r, i) => el("details", { open: i === 0 },
      el("summary", {}, named(r.version), testTag(r), el("small", {}, r.date), r.version === installed ? el("span", { className: "state fine" }, "Installed") : action(r)),
      markdown(changes(r.notes)))),
    foot());
}

// A mod on the server and on the PCs has to match, so say it before the change.
const together = m => m.server ? "This mod also runs on a dedicated server. Update the server and every player together." : "";

function update(m) {
  const go = () => { close(); run("install", { folder: m.folder }, `Updating ${m.name}…`); };
  const notes = m.releases.find(r => r.version === m.newest)?.notes;
  if (m.state !== "hand" && !m.server) return go();
  show(el("h2", {}, `Update ${m.name} to ${named(m.newest)}?`),
    m.state === "hand" && el("p", {}, "You installed this copy by hand. The manager keeps a full backup of it, and your labels, lists and settings stay."),
    m.server && el("p", {}, together(m)),
    notes && markdown(changes(notes)),
    el("div", { className: "foot" }, el("button", { onclick: close }, "Not now"), el("button", { className: "go", onclick: go }, "Update")));
}

function more(folder) {
  const m = view.mods.find(x => x.folder === folder);
  const locked = isLocked();
  const auto = el("select", { ariaLabel: "Updates for this mod", onchange: async e => {
    await run("set_auto", { folder, auto: { all: null, yes: true, no: false }[e.target.value] }, "Saving…");
    more(folder);
  } }, el("option", { value: "all" }, `Same as all mods (${view.auto ? "automatic" : "by hand"})`),
    el("option", { value: "yes" }, "Automatic"), el("option", { value: "no" }, "By hand"));
  auto.value = m.auto === null ? "all" : m.auto ? "yes" : "no";
  const tests = el("select", { ariaLabel: "Test versions of this mod", onchange: async e => {
    await run("set_tests", { folder, tests: { all: null, yes: true, no: false }[e.target.value] }, "Saving…");
    more(folder);
  } }, el("option", { value: "all" }, `Same as all mods (${view.tests ? "shown" : "hidden"})`),
    el("option", { value: "yes" }, "Shown"), el("option", { value: "no" }, "Hidden"));
  tests.value = m.tests === null ? "all" : m.tests ? "yes" : "no";
  show(el("h2", {}, m.name),
    el("div", { className: "row" }, el("div", {}, "Updates", m.held && el("small", {}, "You chose an older version, so this mod stays on it until a newer release comes out. To update now, press Update."),
      m.state === "hand" && el("small", {}, "You installed this copy by hand. The manager keeps a full backup of it when it updates.")), auto),
    !m.experimental && el("div", { className: "row" }, el("div", {}, "Test versions", el("small", {}, "Changes to try before they are published for everyone. You install them yourself from the list below.")), tests),
    el("h3", {}, "Versions"),
    ...(m.releases.length ? m.releases.map(r => el("div", { className: "row" },
      el("div", {}, named(r.version), testTag(r), el("small", {}, r.date)),
      r.version === m.version ? el("span", { className: "state fine" }, "Installed")
        : el("button", { disabled: locked, onclick: () => pick(m, r) }, older(m, r) ? "Go back" : "Install"))) : [el("small", {}, "None yet.")]),
    foot());
}

const older = (m, r) => m.version && m.releases.indexOf(r) > m.releases.findIndex(x => x.version === m.version);

function pick(m, r) {
  const back = older(m, r);
  show(el("h2", {}, back ? `Go back to ${m.name} ${named(r.version)}?` : `Install ${m.name} ${named(r.version)}?`),
    el("p", {}, m.testing && !r.prerelease && back ? "Your labels, lists and settings go back to how they were before the test, because this version may not be able to read newer ones." : "Your labels, lists and settings stay as they are." + (back ? " An older version may not be able to read what a newer one saved. If so, update the mod again." : "")),
    r.prerelease && el("p", {}, "This is a test version. It stays until you change it, or until automatic updates find a newer published version."),
    m.server && el("p", {}, together(m)),
    el("div", { className: "foot" }, el("button", { onclick: () => more(m.folder) }, "Not now"),
      el("button", { className: "go", onclick: () => { close(); run("install", { folder: m.folder, version: r.version }, `Installing ${m.name} ${named(r.version)}…`); } }, back ? "Go back" : "Install")));
}

// Shows something once. Closing it in any way counts as read.
function once(...content) {
  show(...content);
  $("dialog").addEventListener("close", () => window.__TAURI__.core.invoke("call", { name: "seen", args: {} }).catch(() => {}), { once: true });
}

// After an update of the manager.
function news(notes) {
  once(el("h2", {}, "What's new in " + named(view.own_version)), markdown(notes),
    el("div", { className: "foot" }, el("span"), el("button", { className: "main", autofocus: true, onclick: close }, "Got it")));
}

// The first time the manager opens.
function welcome() {
  const point = (name, text) => el("li", {}, el("strong", {}, name + ": "), text);
  once(el("h2", {}, "Welcome to Icarus Field Kit"),
    el("div", { className: "welcome" },
      el("p", { className: "lead" }, "For players who love Icarus but can't play it every day."),
      el("p", {}, "These mods don't play the game for you. They get you back into it faster: find your way, pick up where you left off, and find your things."),
      el("ul", {}, point("Small", "each mod does one job and stays out of your way."),
        point("Still Icarus", "no free items, no shortcuts past the challenge."),
        point("Your choice", "turn any mod on or off, just restart Icarus after making changes.")),
      el("small", {}, "All Field Kit mods are designed to work together. You can use mods from other places alongside them at your own risk. We don't test or support those, since many include game-breaking experiences that don't fit Field Kit."),
      el("button", { className: "main", autofocus: true, onclick: close }, "Choose my mods")));
}

$("folder").onclick = chooseFolder;
// Test versions of the manager are installed from here too, and so is the way back from one.
$("own-notes").onclick = $("own-test").onclick = () => {
  releaseNotes("Icarus Field Kit", view.own_releases, view.own_version, r => {
    const back = r.version === view.own_back;
    return (back || r.version === view.own_test) && el("button", { disabled: !!busy, onclick: e => { e.preventDefault(); close(); run("update_self", { asked: true, version: r.version }, `Installing version ${named(r.version)} of the manager…`); } }, back ? "Go back" : "Install");
  });
};
$("play").onclick = () => run("play", {}, "Updating mods and starting Icarus…");
$("restart").onclick = () => run("update_self", { asked: true }, `Updating the manager to ${named(view.own_newest)}…`);
$("check").onclick = () => run("check", {}, "Checking for updates…");
$("tests-all").onchange = e => run("set_tests_all", { tests: e.target.checked }, "Saving…");
$("auto-all").onchange = e => run("set_auto_all", { auto: e.target.checked }, e.target.checked ? "Updating mods…" : "Saving…");

(async () => {
  await run("view", {}, "Looking for Icarus…");
  await run("update_self", {}, "Checking for a newer version of the manager…");
  if (view?.welcome) welcome();
  else if (view?.news) news(view.news);
  if (!view?.icarus) return;
  const said = message; // that the manager updated itself, or why it could not
  await run("check", {}, "Checking for updates…");
  if (said && !message) { message = said; draw(); }
})();
