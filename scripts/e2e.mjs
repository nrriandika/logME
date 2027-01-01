// Clicks through the real application and checks the files it writes.
// Usage: npm run e2e [-- --shots <folder>]
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { cleanup, EXE, launch, pressShortcut, sleep, TEST_SHORTCUT, until, workspace, writeSettings } from "./lib/app.mjs";
import { iso, writeSample } from "./lib/sample.mjs";

const shots = process.argv.includes("--shots") ? process.argv[process.argv.indexOf("--shots") + 1] : undefined;
if (shots) mkdirSync(shots, { recursive: true });
const shot = (page, name) => shots && page.screenshot(join(shots, `${name}.png`));

const now = new Date();
const today = iso(now);
const daysAgo = (n) => iso(new Date(now.getFullYear(), now.getMonth(), now.getDate() - n));
const passed = [];
let current; // What to describe when a check fails.
async function check(name, body) {
  let timer;
  const limit = new Promise((_, fail) => (timer = setTimeout(() => fail(new Error("Took longer than 30 seconds")), 30_000)));
  try {
    await Promise.race([body(), limit]);
    passed.push(name);
    console.log(`ok    ${name}`);
  } catch (e) {
    console.log(`FAIL  ${name}\n      ${e.message}`);
    if (current) {
      console.log(`      events: ${current.app.marks().map((m) => `${m.event}@${m.at - current.app.started}`).join(" ")}`);
      const state = current.page.eval("window.__TAURI_INTERNALS__.invoke('get_state').then((s) => s.shortcutError)").catch(() => "unknown");
      console.log(`      shortcut error: ${await Promise.race([state, sleep(2000)])}`);
      if (shots) await Promise.race([shot(current.page, "failure"), sleep(3000)]);
    }
    throw e;
  } finally {
    clearTimeout(timer);
  }
}

/** Everything outside logME/, to prove that it never changes. */
function outside(vault) {
  const files = {};
  (function walk(dir) {
    for (const name of readdirSync(dir)) {
      const path = join(dir, name);
      if (path === join(vault, "logME")) continue;
      if (statSync(path).isDirectory()) walk(path);
      else files[path] = `${statSync(path).mtimeMs} ${readFileSync(path, "utf8")}`;
    }
  })(vault);
  return files;
}

/** Press the shortcut and wait, as a person would, until the text field has the cursor. */
async function openCapture(app, page) {
  const shown = () => app.marks().filter((m) => m.event === "capture-shown").length;
  const before = shown();
  await pressShortcut();
  await until("the capture window", () => shown() > before);
  await until("the text field", () => page.eval("document.visibilityState === 'visible' && document.activeElement?.tagName === 'TEXTAREA'"));
  await sleep(100);
}

const daily = (space, date = today) => join(space.vault, "logME/Daily", date.slice(0, 4), date.slice(5, 7), `${date}.md`);
const read = (path) => readFileSync(path, "utf8");
const has = (path, text) => until(`${JSON.stringify(text)} in ${path}`, () => existsSync(path) && read(path).includes(text));

/** First run on an empty vault, and the capture window. */
async function firstRun() {
  const space = workspace();
  writeSettings(space, {});
  writeFileSync(join(space.vault, "Personal.md"), "[[GIS]] not yours\n");
  const before = outside(space.vault);
  const app = await launch(space);
  try {
    const page = await app.page("/");
    current = { app, page };
    await check("setup rejects a folder that does not exist", async () => {
      await page.sees("Choose your Obsidian vault");
      await shot(page, "setup");
      await page.fill("Obsidian vault folder", join(space.root, "nope"));
      await page.click("Use this folder");
      await page.sees("The vault folder is not available");
      assert(!existsSync(join(space.root, "nope")));
      await page.click("Dismiss");
    });
    await check("setup creates the folder structure and no daily file", async () => {
      await page.fill("Obsidian vault folder", space.vault);
      await page.click("Use this folder");
      await page.sees("Nothing recorded today yet");
      assert.deepEqual(readdirSync(join(space.vault, "logME")), ["Daily", "Inbox", "Knowledge", "Monthly", "Projects", "Templates", "Weekly"]);
      assert(!existsSync(daily(space)));
      await shot(page, "today-empty");
    });

    const capture = await app.page("/capture.html");
    await check("the global shortcut opens quick capture with the text field focused", async () => {
      await openCapture(app, capture);
    });
    await check("Escape hides it and keeps the draft", async () => {
      await capture.type("Mapped the first ");
      await shot(capture, "capture");
      await capture.key("Escape", { vk: 27 });
      await until("hidden", () => capture.eval("document.visibilityState === 'hidden'"));
      await openCapture(app, capture);
      assert.equal(await capture.eval("document.querySelector('textarea').value"), "Mapped the first ");
    });
    await check("Ctrl+Enter saves, hides the window and creates the log and project", async () => {
      await capture.type("20 layers");
      await capture.fill("Project", "GIS: Portal");
      await capture.select("Category", "Data Engineering");
      await capture.fill("Tags", "etl");
      await capture.click("#win");
      await capture.key("Enter", { ctrl: true, vk: 13 });
      await until("hidden", () => capture.eval("document.visibilityState === 'hidden'"));
      const text = read(daily(space));
      assert.match(text, /### \d\d:\d\d — Data Engineering\n\nProject: \[\[GIS Portal\]\]\nTags: #win #etl\n\nMapped the first 20 layers\n\n## Blockers/);
      await until("project note", () => existsSync(join(space.vault, "logME/Projects/GIS Portal.md")));
    });
    await check("the next capture reuses project and category", async () => {
      await sleep(300);
      await openCapture(app, capture);
      await until("defaults", () => capture.eval("[...document.querySelectorAll('.fields input, .fields select')].map((e) => e.value).join('|') === 'GIS Portal|Data Engineering|'"));
      await capture.key("Escape", { vk: 27 });
    });
    await check("the main window shows the new entry without being touched", () => page.sees("Mapped the first 20 layers"));
    await check("closing the main window keeps the shortcut working", async () => {
      await app.closeMainWindow();
      await until("main window closed", async () => !(await app.targets()).some((t) => new URL(t.url).pathname === "/"));
      assert(app.isRunning());
      await openCapture(app, capture);
      await capture.key("Escape", { vk: 27 });
    });
    await check("starting logME again brings the main window back", async () => {
      const second = spawn(EXE, [], { env: { ...process.env, LOGME_CONFIG_DIR: space.config }, stdio: "ignore" });
      await new Promise((done) => second.once("exit", done));
      const reopened = await app.page("/");
      await reopened.sees("Mapped the first 20 layers");
      assert.deepEqual(reopened.problems, []);
    });
    await check("files outside logME are untouched", () => assert.deepEqual(outside(space.vault), before));
    assert.deepEqual(capture.problems, [], "console problems");
    assert.deepEqual(page.problems, [], "console problems");
  } finally {
    await app.stop();
    await cleanup(space);
  }
}

/** Every screen, on a vault with two weeks of logs. */
async function screens() {
  const space = workspace();
  writeSample(space.vault, new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1));
  writeSettings(space, { vault: space.vault });
  const app = await launch(space);
  try {
    const page = await app.page("/");
    current = { app, page };
    await check("dashboard shows earlier entries, open tasks and projects", async () => {
      for (const text of ["Unfinished from earlier days", "Prepare the cutover checklist", "PostGIS Migration", "Agreed on the cutover weekend"]) await page.sees(text);
      await shot(page, "today");
    });
    await check("missing reviews are created at startup", async () => {
      const dir = join(space.vault, "logME/Weekly");
      await until("weekly review", () => readdirSync(dir, { recursive: true }).some((f) => f.endsWith(".md")));
    });
    await check("capture on the Today screen", async () => {
      await page.key("n", { ctrl: true });
      await page.type("Checked <b>row counts</b>\n## not a heading");
      await page.click("Save entry");
      await page.sees("Saved to vault at");
      await has(daily(space), "Checked <b>row counts</b>\n\\## not a heading\n");
      assert.equal(await page.eval("document.querySelectorAll('.entry b').length"), 0);
    });
    await check("add a task with priority and project, then tick it", async () => {
      await page.fill("Add a task", "Review indexes");
      await page.select("Priority", "High");
      await page.select("Project", "ArcSDE Maintenance");
      await page.key("Enter", { vk: 13 });
      await has(daily(space), "- [ ] Review indexes [[ArcSDE Maintenance]] #p1\n");
      await page.click("Review indexes", "check");
      await has(daily(space), "- [x] Review indexes [[ArcSDE Maintenance]] #p1\n");
    });
    await check("ticking with the keyboard keeps the focus on the task", async () => {
      const box = "document.activeElement.matches('input[type=checkbox]') && document.activeElement.closest('label').innerText.trim() === 'Review indexes'";
      await page.eval("[...document.querySelectorAll('label')].find((l) => l.innerText.trim() === 'Review indexes').control.focus()");
      for (const [mark, message] of [[" ", undefined], ["x", "Task completed."]]) {
        await page.key(" ", { code: "Space", vk: 32 });
        await has(daily(space), `- [${mark}] Review indexes`);
        if (message) await page.sees(message);
        await sleep(200);
        assert(await page.eval(box), "focus moved");
      }
    });
    await check("two quick clicks on a task leave it as it was", async () => {
      const box = "[...document.querySelectorAll('label')].find((l) => l.innerText.trim() === 'Review indexes').control";
      for (const gap of [0, 0, 15, 15, 30, 30, 60, 60]) {
        await page.key(" ", { code: "Space", vk: 32 });
        await sleep(gap);
        await page.key(" ", { code: "Space", vk: 32 });
        await sleep(500);
        assert(read(daily(space)).includes("- [x] Review indexes"), `the file is wrong after ${gap} ms`);
        assert.equal(await page.eval(`${box}.checked`), true, `the checkbox is wrong after ${gap} ms`);
      }
    });
    await check("tags become chips that can be removed, and a chosen project survives a reload", async () => {
      await page.fill("Project", "Web GIS Portal");
      await page.fill("Tags", "alpha, beta gamma");
      const chips = () => page.eval("[...document.querySelectorAll('.chip')].map((c) => c.innerText.trim()).join(' ')");
      await until("two chips", async () => (await chips()) === "#alpha #beta");
      await page.click("#impact");
      await page.click("Remove tag alpha");
      await until("alpha is gone", async () => (await chips()) === "#beta #impact");
      await shot(page, "composer");
      await page.eval("dispatchEvent(new Event('focus'))");
      await sleep(300);
      assert.equal(await page.eval("document.querySelector('.fields input').value"), "Web GIS Portal");
      await page.fill("What did you do?", "Chips and all");
      await page.key("Enter", { ctrl: true, vk: 13 });
      await has(daily(space), "\n\nProject: [[Web GIS Portal]]\nTags: #impact #beta #gamma\n\nChips and all\n");
      await until("chips cleared", async () => (await chips()) === "");
    });
    const row = (text) => `[...document.querySelectorAll('.entry')].find((e) => e.innerText.includes(${JSON.stringify(text)}))`;
    const press = (text, action) => page.eval(`${row(text)}.querySelector('button[aria-label^=${action}]').click()`);
    await check("edit an entry: Escape cancels, Ctrl+Enter saves, a change outside is not overwritten", async () => {
      await until("the entry", () => page.eval(`!!${row("Chips and all")}`));
      const at = await page.eval(`(() => { const r = ${row("Chips and all")}.getBoundingClientRect(); return { x: r.x + 80, y: r.y + 20 }; })()`);
      await page.send("Input.dispatchMouseEvent", { type: "mouseMoved", ...at });
      await until("the actions on hover", () => page.eval(`getComputedStyle(${row("Chips and all")}.querySelector('.actions')).opacity === "1"`));
      await shot(page, "entry-hover");
      const before = read(daily(space));
      await press("Chips and all", "Edit");
      await until("the editor", () => page.eval("document.activeElement.closest('.entry') && document.activeElement.value === 'Chips and all'"));
      await shot(page, "entry-edit");
      await page.type("lost ");
      await page.key("Escape", { vk: 27 });
      await until("focus back on the button", () => page.eval("document.activeElement.getAttribute('aria-label')?.startsWith('Edit entry')"));
      assert.equal(read(daily(space)), before);
      await press("Chips and all", "Edit");
      await until("the editor", () => page.eval("document.activeElement.tagName === 'TEXTAREA'"));
      await page.eval("document.activeElement.select()");
      await page.type("Edited text");
      await page.key("Enter", { ctrl: true, vk: 13 });
      await page.sees("Entry updated.");
      assert.equal(read(daily(space)), before.replace("Chips and all", "Edited text"));
      await until("the new text", () => page.eval(`!!${row("Edited text")}`));
      await press("Edited text", "Edit");
      await page.eval("document.activeElement.select()");
      await page.type("Mine");
      writeFileSync(daily(space), read(daily(space)).replace("Edited text", "Theirs"));
      await page.sees("This entry was changed or moved outside logME");
      assert.equal(await page.eval("[...document.querySelectorAll('textarea')].at(-1).value"), "Mine");
      await page.click("Save changes");
      await page.sees("That entry was changed outside logME");
      assert(read(daily(space)).includes("Theirs"));
      await page.click("Dismiss");
      await page.click("Cancel");
    });
    await check("delete an entry after asking", async () => {
      const before = read(daily(space));
      await press("Theirs", "Delete");
      await page.sees("Delete this entry from the daily log?");
      await page.key("Enter", { vk: 13 }); // The safe answer has the focus.
      await page.gone("Delete this entry from the daily log?");
      assert.equal(read(daily(space)), before);
      await press("Theirs", "Delete");
      await page.click("Delete");
      await page.sees("Entry deleted.");
      await until("the entry is gone", () => page.eval(`!${row("Theirs")}`));
      assert(!read(daily(space)).includes("Theirs") && read(daily(space)).includes("row counts"));
    });
    await check("move unfinished tasks to today", async () => {
      await page.click("Move to today");
      await page.sees("Moved 3 tasks to today.");
      await page.gone("Unfinished from earlier days");
      assert.equal(read(daily(space)).match(/- \[ \] Prepare the cutover checklist/g).length, 1);
    });
    await check("an edit made outside appears by itself", async () => {
      writeFileSync(daily(space), read(daily(space)).replace("## Blockers\n", "### 23:58 — Meetings\n\nTyped in Obsidian\n\n## Blockers\n"));
      await page.sees("Typed in Obsidian");
    });
    await check("logs: search, open a day, arrow keys", async () => {
      await page.key("2", { ctrl: true });
      await page.fill("Search all logs", "gist index");
      await page.sees("Optimized spatial query using GiST index.");
      await until("one result", () => page.eval("document.querySelectorAll('nav[aria-label=Days] a').length === 1"));
      await page.fill("Search all logs", "zzz");
      await page.sees('No log contains "zzz".');
      await page.fill("Search all logs", " ");
      await page.click(today, "link");
      await page.sees("Typed in Obsidian");
      await page.eval("document.querySelector('nav[aria-label=Days] a').focus()");
      await page.key("ArrowDown", { vk: 40 });
      await until("next day", () => page.eval("location.hash !== '#logs/" + today + "'"));
      await shot(page, "logs");
    });
    await check("projects: add, refuse a duplicate, rename with links, archive, restore", async () => {
      await page.key("3", { ctrl: true });
      await page.fill("New project", "Drone Imagery");
      await page.click("Add project");
      await page.sees("Drone Imagery");
      await page.fill("New project", "drone imagery");
      await page.click("Add project");
      await page.sees("already exists");
      await page.click("Dismiss");
      await page.click("Rename PostGIS Migration");
      await page.fill("New name for", "PostGIS Platform");
      await page.click("Save name");
      await page.sees("Links updated in");
      assert(read(daily(space)).includes("[[PostGIS Platform]]") && !read(daily(space)).includes("[[PostGIS Migration]]"));
      await page.click("Archive Drone Imagery");
      await page.click("Archived (1)", "summary");
      await page.click("Restore Drone Imagery");
      await page.gone("Archived (1)");
      await shot(page, "projects");
    });
    await check("daily review: add notes and save into the log", async () => {
      await page.key("4", { ctrl: true });
      await page.click("Daily");
      await page.fill("Add a blocker", "Licence server is down");
      await page.key("Enter", { vk: 13 });
      await has(daily(space), "## Blockers\n\n- Licence server is down\n");
      await page.click("Save review to daily log");
      await has(daily(space), "## Daily Review\n\n### Activities completed\n");
      await shot(page, "review-daily");
    });
    await check("weekly review: save, reflect, detect hand edits, replace", async () => {
      // The sample always has entries seven days ago, but the start-up catch-up may have made that file.
      await page.eval(`location.hash = "reviews/weekly/${daysAgo(7)}"`);
      await page.sees("Activity breakdown");
      await page.click("Save review to weekly note");
      await page.fill("Add to your reflection", "Good pace");
      await page.click("Add reflection");
      await page.sees("Added under Reflection.");
      const dir = join(space.vault, "logME/Weekly");
      const file = readdirSync(dir, { recursive: true }).map((f) => join(dir, f)).find((f) => f.endsWith(".md") && read(f).includes("Good pace"));
      const edited = read(file).replace("## Key accomplishments", "## My accomplishments");
      writeFileSync(file, edited);
      await page.click("Save review to weekly note");
      await page.sees("You edited the generated part");
      assert.equal(read(file), edited);
      await shot(page, "review-weekly");
      await page.click("Keep my version");
      await page.gone("You edited the generated part");
      await page.click("Save review to weekly note");
      await page.click("Replace my edits");
      await has(file, "## Key accomplishments");
      assert(read(file).includes("Good pace"));
      assert.equal(readdirSync(join(space.config, "backups")).length, 1);
    });
    await check("monthly review and an empty period", async () => {
      await page.click("Monthly");
      await page.sees("Project progress");
      await page.eval('location.hash = "reviews/monthly/2020-01-01"');
      await page.sees("Nothing was recorded in this period");
      await page.click("Next");
      await page.sees("February 2020");
      await page.click("This month");
    });
    const settings = () => JSON.parse(read(join(space.config, "settings.json")));
    await check("settings: options, categories, shortcut", async () => {
      await page.key("5", { ctrl: true });
      await page.click("Move unfinished tasks", "check");
      await until("saved", () => settings().autoCarryover === true);
      await page.fill("New category", "Remote Sensing");
      await page.click("Add category");
      await until("added", () => settings().categories.some((c) => c.name === "Remote Sensing"));
      await page.click("Rename Learning");
      await page.fill("New name for Learning", "Training");
      await page.key("Enter", { vk: 13 });
      await until("renamed", () => settings().categories.some((c) => c.name === "Training" && c.former[0] === "Learning"));
      await page.click("Archive Meetings");
      await page.sees("Archived (1)");
      assert.equal(await page.eval("document.querySelectorAll('nav a kbd').length"), 0);
      for (const text of ["Hotkeys", "Ctrl+N", "Ctrl+B"]) await page.sees(text);
      await page.click(TEST_SHORTCUT);
      await page.key("F12", { ctrl: true, alt: true, shift: true, vk: 123 });
      await page.sees("Quick capture opens with Ctrl+Alt+Shift+F12.");
      assert.equal(settings().shortcut, "Ctrl+Alt+Shift+F12");
    });
    await check("density and the sidebar are remembered", async () => {
      await page.click("Compact", "check");
      await until("saved", () => settings().density === "compact");
      assert.equal(await page.eval("getComputedStyle(document.querySelector('.option')).minHeight && document.documentElement.dataset.density"), "compact");
      const width = () => page.eval("document.querySelector('nav').offsetWidth");
      const wide = await width();
      await page.key("b", { ctrl: true });
      await until("saved", () => settings().sidebarCollapsed === true);
      await until("narrow", async () => (await width()) < wide / 2);
      await page.click("Today", "link");
      await page.sees("Priorities");
      await shot(page, "today-compact-collapsed");
      await page.click("Settings", "link");
      await page.click("Comfortable", "check");
      await until("saved", () => settings().density === "comfortable");
      await page.click("Collapse sidebar");
      await until("wide again", async () => (await width()) === wide);
      await page.key("1", { ctrl: true });
      await page.sees("Priorities");
      await shot(page, "today-comfortable");
      await page.key("5", { ctrl: true });
      await page.click("Default", "check");
      await until("saved", () => settings().density === "default" && settings().sidebarCollapsed === false);
    });
    await check("automatic carryover runs with the next entry", async () => {
      const yesterday = daily(space, daysAgo(1));
      mkdirSync(dirname(yesterday), { recursive: true });
      writeFileSync(yesterday, `${existsSync(yesterday) ? read(yesterday) : ""}\n- [ ] Left over\n`);
      await page.key("1", { ctrl: true });
      await page.sees("Unfinished from earlier days");
      await page.fill("What did you do?", "Second entry");
      await page.key("Enter", { ctrl: true, vk: 13 });
      await has(daily(space), "- [ ] Left over\n");
      await has(yesterday, "- [>] Left over\n");
    });
    await check("light and dark themes on every screen, wide and 380 pixels", async () => {
      for (const [label, scheme] of [["Dark", "dark"], ["Light", "light"]]) {
        await page.eval('location.hash = "settings"');
        await page.click(label, "check");
        await until(`${scheme} theme`, () => page.eval(`matchMedia("(prefers-color-scheme: ${scheme})").matches`));
        for (const width of [380, 720, 1080]) {
          await page.send("Emulation.setDeviceMetricsOverride", { width, height: 760, deviceScaleFactor: 1, mobile: false });
          for (const screen of ["today", "logs", "projects", `reviews/weekly/${daysAgo(7)}`, "settings"]) {
            await page.eval(`location.hash = "${screen}"`);
            await sleep(120);
            const over = await page.eval("document.documentElement.scrollWidth - innerWidth");
            assert(over <= 0, `${screen} overflows by ${over}px at ${width}px`);
            await shot(page, `${screen.split("/")[0]}-${scheme}-${width}`);
          }
        }
      }
      await page.send("Emulation.clearDeviceMetricsOverride");
    });
    await check("every control can be reached with Tab and shows focus", async () => {
      await page.eval('location.hash = "today"');
      await sleep(200);
      const wanted = await page.eval("(document.activeElement.blur(), [...document.querySelectorAll('a,button:enabled,input,select,textarea')].filter((e) => e.getClientRects().length).length)");
      const seen = await (async () => {
        for (let i = 0; i < wanted + 2; i++) {
          await page.key("Tab", { vk: 9 });
          const outlined = await page.eval("(() => { const e = document.activeElement; (window.seen ??= new Set()).add(e); return e === document.body || getComputedStyle(e).outlineStyle !== 'none'; })()");
          assert(outlined, "focused control without an outline");
        }
        return page.eval("(window.seen.delete(document.body), window.seen.size)");
      })();
      assert.equal(seen, wanted);
    });
    assert.deepEqual(page.problems, [], "console problems");
  } finally {
    await app.stop();
    await cleanup(space);
  }
}

/** A vault on a drive that is no longer there. */
async function missingVault() {
  const space = workspace();
  writeSettings(space, { vault: join(space.root, "unplugged") });
  const app = await launch(space);
  try {
    const page = await app.page("/");
    current = { app, page };
    await check("a missing vault is explained and not created", async () => {
      await page.sees("Your vault is not available");
      assert(!existsSync(join(space.root, "unplugged")));
      mkdirSync(join(space.root, "unplugged"));
      await page.click("Try again");
      await page.sees("Nothing recorded today yet");
    });
  } finally {
    await app.stop();
    await cleanup(space);
  }
}

// One at a time: only one copy of the application can run, and they share the shortcut.
// `--only screens` repeats one part while working on it.
const parts = { firstRun, screens, missingVault };
const only = process.argv.includes("--only") ? process.argv[process.argv.indexOf("--only") + 1] : undefined;
for (const [name, part] of Object.entries(parts)) if (!only || only === name) await part();
console.log(`\n${passed.length} checks passed`);
