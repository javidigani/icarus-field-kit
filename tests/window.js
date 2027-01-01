// Drives the window in a test kit, for real installs, updates and going back.
//
// node tests/window.js <test kit> <folder for screenshots>
//     the window code in Chromium against the real manager-core
// node tests/window.js <test kit> <folder for screenshots> --app <app.exe> <version it updates itself to>
//     the real app, on Windows
const { chromium } = require("playwright");
const { spawn } = require("child_process");
const { createInterface } = require("readline");
const fs = require("fs"), path = require("path"), assert = require("assert");
const [kit, shots] = process.argv.slice(2).map(p => path.resolve(p));
const app = process.argv[4] === "--app" && path.resolve(process.argv[5]), newer = process.argv[6];
const mods = path.join(kit, "Icarus/Icarus/Binaries/Win64/ue4ss/Mods");
const problems = [], outside = [];

function watch(page) {
  page.on("pageerror", e => problems.push(String(e)));
  page.on("console", m => m.type() === "error" && problems.push(m.text()));
}

async function openApp(start = true) {
  const port = 9333;
  if (start) spawn(app, ["--test", kit], { stdio: "ignore", detached: true,
    env: { ...process.env, TEST_PORT: port } });
  // It updates itself and starts again, so keep looking until the newer version answers.
  let last = "";
  const saw = what => { if (what !== last) console.log("waiting for the app:", last = what); };
  for (const end = Date.now() + 60000; Date.now() < end; await new Promise(r => setTimeout(r, 500))) {
    try {
      const browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`, { timeout: 5000 });
      const page = browser.contexts()[0].pages()[0];
      const text = await page.locator("body").innerText({ timeout: 2000 });
      if (text.includes("Version " + newer)) { watch(page); return { browser, page }; }
      saw(text.replace(/\s+/g, " ").slice(0, 300));
      await browser.close();
    } catch (e) { saw(String(e).split("\n")[0]); } // not open yet, or just closing
  }
  throw new Error("the updated app did not open");
}

async function openInChromium() {
  const bridge = spawn(path.join(__dirname, "../target/debug/examples/bridge"), [kit], { stdio: ["pipe", "pipe", "inherit"] });
  const waiting = [];
  createInterface({ input: bridge.stdout }).on("line", line => waiting.shift()(JSON.parse(line)));
  const browser = await chromium.launch();
  // At a device scale of 2, Playwright lays out frames from another address at half their size.
  const page = await browser.newPage({ viewport: { width: 1080, height: 760 } });
  watch(page);
  await page.exposeFunction("bridge", ask => new Promise(done => { waiting.push(done); bridge.stdin.write(JSON.stringify(ask) + "\n"); }));
  await page.addInitScript(() => {
    window.__TAURI__ = { core: { invoke: async (_, ask) => {
      if (ask.name === "update_self") window.asked = ask.args.asked, window.version = ask.args.version, ask = { name: "view", args: {} }; // the app does this one itself
      const a = await window.bridge(ask); if (a.err) throw a.err; return a.ok;
    } } };
  });
  // Stands in for the app's own sim: address, with the same rules.
  const csp = fs.readFileSync(path.join(__dirname, "../app/simulation-csp.txt"), "utf8").trim();
  await page.route(/^(?!file:|data:|blob:)/, route => {
    const url = new URL(route.request().url());
    const file = path.join(__dirname, "../sims", path.basename(url.pathname) + ".html");
    if (url.hostname !== "sim.localhost" || !fs.existsSync(file)) { outside.push(url.href); return route.abort(); }
    return route.fulfill({ body: fs.readFileSync(file), contentType: "text/html; charset=utf-8", headers: { "Content-Security-Policy": csp } });
  });
  await page.goto("file://" + path.join(__dirname, "../ui/index.html"));
  return { browser, page, stop: () => bridge.stdin.end() };
}

(async () => {
  const { browser, page, stop } = await (app ? openApp() : openInChromium());
  const shot = name => page.screenshot({ path: path.join(shots, name + ".png") });
  const mod = name => page.locator(".mod", { has: page.getByRole("heading", { name }) });
  const button = (where, name) => where.getByRole("button", { name, exact: true });
  const dialog = page.locator("dialog");
  const idle = () => page.waitForFunction(() => view.icarus && !busy);

  if (app) await page.getByText(`The manager updated itself to ${newer}.`).waitFor();
  await page.getByText("Welcome to Icarus Field Kit").waitFor(); await page.waitForTimeout(300);
  await shot("0-welcome");
  await button(dialog, "Choose my mods").click(); await dialog.first().waitFor({ state: "hidden" });
  assert.equal(await page.getByText("What's new in").count(), 0, "no release notes for someone new");
  await page.getByText("Is this your Icarus?").waitFor(); await page.waitForTimeout(300);
  await shot("0-confirm-folder");
  assert(await page.getByText(path.join(kit, "Icarus"), { exact: true }).isVisible());
  await button(page, "Yes, use this folder").click();
  await page.getByText("Checked ").waitFor(); await idle();
  const checked = await page.locator("#checked").innerText();
  assert.match(await page.locator("#own").innerText(), app ? new RegExp("^Latest: " + newer.replaceAll(".", "\\.") + "$") : /^Latest: \d+\.\d+\.\d+$/);
  await page.waitForTimeout(1100);
  await button(page, "Check for updates").click(); await idle();
  assert.notEqual(await page.locator("#checked").innerText(), checked, "the time of the check moves on");
  assert.match(await mod("Box Sorting").innerText(), /Update ready: 1\.2\.0/);
  await shot("1-first-open");

  // Test versions and the experimental mod only show with the switch on.
  const tests = page.locator("#bar .switch", { hasText: "Show test versions" });
  assert.equal(await mod("Icon Bar").count(), 0);
  await tests.click(); await idle();
  assert.equal(await page.locator(".group", { hasText: "Experiments" }).locator(".mod").count(), 1);

  // Look at every simulation, then turn on the first mod from there.
  const sim = page.locator("#sim");
  await button(mod("Minimap"), "Simulation").click();
  for (const [width, height] of [[1080, 760], [760, 520]]) {
    await page.setViewportSize({ width, height });
    for (const folder of fs.readdirSync(path.join(__dirname, "../sims")).map(f => f.replace(".html", ""))) {
      const title = await sim.locator("h2").innerText();
      const handle = await sim.locator("iframe").elementHandle();
      const frame = await handle.contentFrame();
      await frame.waitForLoadState("load"); await page.waitForTimeout(400);
      const size = await frame.evaluate(() => ({ h: document.documentElement.scrollHeight - innerHeight, w: document.documentElement.scrollWidth - innerWidth, inner: innerWidth + "x" + innerHeight + "@" + devicePixelRatio }));
      console.log(`${width}x${height} ${title}: ${size.h} px too tall, ${size.w} px too wide, area ${size.inner}`);
      assert(size.w <= 0 && size.h <= 0, title + " doesn't fit");
      await shot(`sim-${width}-${title.replace(/ /g, "-")}`);
      await button(sim, "Next mod").click();
    }
  }
  await page.setViewportSize({ width: 1080, height: 760 });
  await button(sim, "Turn on").click();
  await sim.getByText("On", { exact: true }).waitFor(); await idle();
  await button(sim, "Close").click();
  assert.match(await mod("Minimap").innerText(), /1\.2\.0[\s\S]*Up to date/);

  await button(mod("Box Sorting"), "Update").click();
  const notes = dialog.locator(".markdown");
  await notes.getByRole("heading", { name: "Fixed", exact: true }).waitFor();
  assert(!/By hand|ffff|pretend release/.test(await notes.innerText()), "only what changed");
  assert.equal(await notes.locator("ul li").count(), 2);
  assert.equal(await notes.locator("strong").innerText(), "labels");
  assert.equal(await notes.locator("p code").innerText(), "Mods\\");
  assert.equal(await notes.locator("pre").innerText(), "0123  a.zip");
  assert.equal(await notes.locator("td").count(), 2);
  assert.equal(await notes.locator("img, script").count(), 0, "HTML in the notes stays out of the page");
  assert(!/[#*`\[\]<>]/.test(await notes.innerText()), "no Markdown signs are left");
  const before = page.url();
  await notes.getByRole("link", { name: "README" }).click();
  assert.equal(page.url(), before, "a link doesn't replace the window");
  await shot("2-take-over");
  await button(dialog, "Update").click(); await idle();
  assert.equal(fs.readFileSync(path.join(mods, "IcarusFieldKit_BoxSorting/boxes_TEST.txt"), "utf8"), "made-up labels\n");
  assert.match(await mod("Box Sorting").innerText(), /1\.2\.0/);
  assert(!fs.existsSync(path.join(mods, "IcarusDumpBox")), "the copy under the old name is gone");

  await mod("Minimap").locator(".switch").click(); await idle();
  assert(!fs.existsSync(path.join(mods, "IcarusFieldKit_Minimap/enabled.txt")));

  await button(mod("Cairn Atlas"), "Versions").click();
  await dialog.locator(".row", { hasText: "1.1.0" }).getByRole("button", { name: "Install" }).click();
  await button(dialog, "Install").click(); await idle();
  assert.match(await mod("Cairn Atlas").innerText(), /1\.1\.0[\s\S]*Staying here\. Update ready: 1\.2\.0/);
  await page.locator("#bar .switch", { hasText: "automatically" }).click(); await idle();
  await button(page, "Play Icarus").click(); await idle();
  assert.match(await mod("Cairn Atlas").innerText(), /1\.1\.0/, "a mod they went back on is not updated by itself");
  await button(mod("Cairn Atlas"), "Versions").click();
  await dialog.getByLabel("Updates for this mod").selectOption("yes"); await idle();
  await page.getByText("Updated Cairn Atlas.").waitFor();
  await button(dialog, "Close").click();
  await shot("3-after-updates");

  await button(mod("Box Sorting"), "Versions").click();
  await shot("4-versions");
  assert.equal(await dialog.getByText("on this PC").count(), 0);
  await dialog.locator(".row", { hasText: "1.1.0" }).getByRole("button", { name: "Go back" }).click();
  await shot("5-go-back");
  await button(dialog, "Go back").click(); await idle();
  assert.match(await mod("Box Sorting").innerText(), /1\.1\.0[\s\S]*Staying here/);
  await button(page, "Check for updates").click(); await idle();
  assert.match(await mod("Box Sorting").innerText(), /1\.1\.0[\s\S]*Staying here/, "it stays after going back");
  // 1.1.0 is from before the mods were renamed, so the folder has its earlier name again.
  assert(!fs.existsSync(path.join(mods, "IcarusFieldKit_BoxSorting")));
  assert.equal(fs.readFileSync(path.join(mods, "IcarusVanillaPlus_BoxSorting/boxes_TEST.txt"), "utf8"), "made-up labels\n");

  await mod("Box Sorting").getByRole("button", { name: "Release notes" }).click();
  assert.equal(await dialog.locator("details").count(), 2);
  assert(await dialog.getByText("Another thing").first().isVisible());
  await dialog.locator("summary", { hasText: "1.1.0" }).click();
  await shot("11-release-notes");
  await button(dialog, "Close").click();
  assert.equal(await page.locator("#own-notes").isVisible(), !!app); // the kit has the manager's release only for the real app

  // While Icarus runs, mods can be turned on and off, but not updated.
  await page.evaluate(() => { view.running = true; draw(); });
  assert(await mod("Icon Bar").locator("input").isEnabled() && await button(mod("Box Sorting"), "Update").isDisabled());
  await shot("8-while-running");
  await mod("Icon Bar").locator(".switch").click(); await idle();
  assert(fs.existsSync(path.join(mods, "IcarusFieldKit_ModBar/enabled.txt")));
  await mod("Icon Bar").scrollIntoViewIfNeeded();
  assert.equal(await page.evaluate(() => { scrollTo(0, 9999); return scrollY; }), 0, "only the list scrolls, not the window");
  await shot("7-icon-bar");

  // Automatic updates are on, and still leave test versions alone. One is installed by picking it.
  await page.evaluate(() => { view.running = false; draw(); });
  await mod("Network Graph").locator(".switch").click(); await idle();
  await button(page, "Check for updates").click(); await idle();
  assert.match(await mod("Network Graph").innerText(), /1\.2\.0[\s\S]*Up to date[\s\S]*Test ready: 1\.3\.0 test 1/);
  await shot("12-test-ready");
  await button(mod("Network Graph"), "Test ready: 1.3.0 test 1").click();
  await shot("13-test-versions-of-a-mod");
  await dialog.locator(".row", { hasText: "1.3.0 test 1" }).getByRole("button", { name: "Install" }).click();
  await dialog.getByText("This is a test version.").waitFor();
  assert(!/false|null|undefined/.test(await dialog.first().innerText()));
  await shot("14-install-test");
  await button(dialog, "Install").click(); await idle();
  assert.match(await mod("Network Graph").innerText(), /1\.3\.0 test 1[\s\S]*Test version/);
  // Hidden again: the installed one stays, and the experimental mod is off and gone.
  await tests.click(); await idle();
  assert.match(await mod("Network Graph").innerText(), /1\.3\.0 test 1[\s\S]*Test version/);
  assert.equal(await mod("Icon Bar").count(), 0);
  assert(!fs.existsSync(path.join(mods, "IcarusFieldKit_ModBar/enabled.txt")));
  await button(mod("Network Graph"), "Versions").click();
  await dialog.locator(".row", { hasText: "1.2.0" }).getByRole("button", { name: "Go back" }).click();
  await button(dialog, "Go back").click(); await idle();
  assert.match(await mod("Network Graph").innerText(), /1\.2\.0[\s\S]*Up to date/);

  const latest = fs.readFileSync(path.join(__dirname, "../RELEASE_NOTES.md"), "utf8").replace(/^.*\n/, "");
  await page.evaluate(text => news(text), latest);
  assert.equal(await dialog.locator(".markdown li").count(), latest.match(/^- /gm).length);
  await shot("9-news");
  await button(dialog, "Got it").click();

  await page.setViewportSize({ width: 760, height: 520 });
  assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), "no sideways scrolling");
  await shot("6-small-window");
  // A newer manager comes out while this one is open: a button restarts it into the update.
  assert(await page.locator("#restart").isHidden());
  const own = path.join(kit, "releases/icarus-field-kit.json");
  const release = tag => fs.writeFileSync(own, JSON.stringify([{ tag_name: tag, assets: [{ name: `IcarusFieldKit-${tag}.zip`, browser_download_url: "x", digest: "sha256:0" }] }]));
  if (!app) {
    // A test version of the manager is only offered, and installed from its release notes.
    release("v100.0.0-test.1");
    await tests.click(); await idle();
    await button(page, "Check for updates").click(); await idle();
    assert.match(await page.locator("#own").innerText(), /^Latest/);
    assert(await page.locator("#restart").isHidden());
    assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), "no sideways scrolling with a test version");
    await button(page, "Test ready: 100.0.0 test 1").click();
    await page.waitForTimeout(200); await shot("15-test-of-the-manager");
    await button(dialog, "Install").click(); await idle();
    assert.equal(await page.evaluate(() => window.version), "100.0.0-test.1");
    await tests.click(); await idle();
    assert(await page.locator("#own-test").isHidden());
  }
  if (app) fs.writeFileSync(own, fs.readFileSync(own, "utf8").replace(`"v${newer}"`, '"v100.0.0"'));
  else release("v100.0.0");
  await button(page, "Check for updates").click(); await idle();
  assert.equal(await page.locator("#own").innerText(), "Update ready: 100.0.0");
  assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), "no sideways scrolling with the button");
  await shot("10-restart-small-window");
  await page.setViewportSize({ width: 1080, height: 760 });
  await shot("10-restart");
  await page.locator("#own-notes").click();
  await dialog.getByText("100.0.0").waitFor();
  await button(dialog, "Close").click();
  const closed = new Promise(done => browser.once("disconnected", done));
  await button(page, "Restart to update").click();
  if (app) {
    // The pretend release holds the same program, so the version stays as it was.
    await closed; // the open one really ended
    const again = await openApp(false);
    await again.page.getByText(`The manager updated itself to ${newer}.`).waitFor();
    await again.browser.close();
  } else { await idle(); assert.equal(await page.evaluate(() => window.asked), true); }

  assert.deepEqual(outside, [], "a simulation asked for something outside its file");
  assert.deepEqual(problems, []);
  console.log("window test passed");
  await browser.close(); stop?.();
  process.exit(0);
})().catch(e => { console.error(e); process.exit(1); });
