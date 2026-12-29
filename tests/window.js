// Drives the real window code against the real manager-core, in a test kit.
// node tests/window.js <test kit> <folder for screenshots>
const { chromium } = require("playwright");
const { spawn } = require("child_process");
const { createInterface } = require("readline");
const fs = require("fs"), path = require("path"), assert = require("assert");
const [kit, shots] = process.argv.slice(2).map(p => path.resolve(p));
const mods = path.join(kit, "Icarus/Icarus/Binaries/Win64/ue4ss/Mods");

(async () => {
  const bridge = spawn(path.join(__dirname, "../target/debug/examples/bridge"), [kit], { stdio: ["pipe", "pipe", "inherit"] });
  const waiting = [];
  createInterface({ input: bridge.stdout }).on("line", line => waiting.shift()(JSON.parse(line)));
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1080, height: 760 }, deviceScaleFactor: 2 });
  const problems = [];
  page.on("pageerror", e => problems.push(String(e)));
  page.on("console", m => m.type() === "error" && problems.push(m.text()));
  await page.exposeFunction("bridge", ask => new Promise(done => { waiting.push(done); bridge.stdin.write(JSON.stringify(ask) + "\n"); }));
  await page.addInitScript(() => {
    window.__TAURI__ = { core: { invoke: async (_, ask) => { const a = await window.bridge(ask); if (a.err) throw a.err; return a.ok; } } };
  });
  const shot = name => page.screenshot({ path: path.join(shots, name + ".png") });
  const mod = name => page.locator(".mod", { has: page.getByRole("heading", { name }) });
  const button = (where, name) => where.getByRole("button", { name, exact: true });
  const dialog = page.locator("dialog");
  const idle = () => page.waitForFunction(() => !document.querySelector("#check").disabled);

  await page.goto("file://" + path.join(__dirname, "../ui/index.html"));
  await page.getByText("Checked ").waitFor(); await idle();
  await shot("1-first-open");

  await button(mod("Minimap"), "Install").click(); await idle();
  assert.match(await mod("Minimap").innerText(), /0\.2\.0[\s\S]*Up to date/);

  await button(mod("Box Sorting"), "Update").click();
  await shot("2-take-over");
  await button(dialog, "Update").click(); await idle();
  assert.equal(fs.readFileSync(path.join(mods, "IcarusDumpBox/boxes_TEST.txt"), "utf8"), "made-up labels\n");
  assert.match(await mod("Box Sorting").innerText(), /0\.2\.0/);

  await mod("Minimap").locator(".switch").click(); await idle();
  assert(!fs.existsSync(path.join(mods, "IcarusMinimapBridge/enabled.txt")));

  await button(mod("Cairn Atlas"), "Versions").click();
  await dialog.locator(".row", { hasText: "0.1.0" }).getByRole("button", { name: "Install" }).click();
  await button(dialog, "Install").click(); await idle();
  assert.match(await mod("Cairn Atlas").innerText(), /0\.1\.0[\s\S]*Staying here, 0\.2\.0 is out/);
  await page.locator("#bar .switch").click(); await idle();
  await button(page, "Play Icarus").click(); await idle();
  assert.match(await mod("Cairn Atlas").innerText(), /0\.1\.0/, "a mod they went back on is not updated by itself");
  await button(mod("Cairn Atlas"), "Versions").click();
  await dialog.locator("select").selectOption("yes"); await idle();
  await button(dialog, "Close").click();
  await button(page, "Play Icarus").click(); await page.getByText("Updated Cairn Atlas.").waitFor(); await idle();
  await shot("3-after-updates");

  await button(mod("Box Sorting"), "Versions").click();
  await shot("4-versions");
  await dialog.locator(".row", { hasText: "Your copy" }).getByRole("button", { name: "Go back" }).click();
  await shot("5-go-back");
  await dialog.getByRole("button", { name: /Use the saved files from then/ }).click(); await idle();
  assert.match(await mod("Box Sorting").innerText(), /By hand/);

  await page.setViewportSize({ width: 760, height: 520 });
  assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), "no sideways scrolling");
  await shot("6-small-window");
  assert.deepEqual(problems, []);
  console.log("window test passed");
  await browser.close(); bridge.stdin.end();
})().catch(e => { console.error(e); process.exit(1); });
