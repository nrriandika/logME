// Measures the release build on a temporary vault. Usage: npm run perf
// Close logME first: only one copy can run.
import { cpus, release, totalmem } from "node:os";
import { statSync } from "node:fs";
import { cleanup, EXE, launch, memory, pressShortcut, sleep, until, workspace, writeSettings } from "./lib/app.mjs";
import { writeSample } from "./lib/sample.mjs";

const RUNS = 6;
const SETTLE = 10_000;
const median = (list) => list.toSorted((a, b) => a - b)[Math.floor(list.length / 2)];
const p95 = (list) => list.toSorted((a, b) => a - b)[Math.ceil(list.length * 0.95) - 1];
const ms = (n) => `${n.toFixed(n < 10 ? 1 : 0)} ms`;
const rows = [];
const report = (name, value) => rows.push([name, value]);
/** With a handful of samples a percentile would only repeat the maximum. */
const spread = (list) =>
  `median ${ms(median(list))}, ${list.length < 20 ? "" : `95th percentile ${ms(p95(list))}, `}max ${ms(Math.max(...list))} (n=${list.length})`;

const space = workspace();
const DAYS = 750;
writeSample(space.vault, new Date(), DAYS);
writeSettings(space, { vault: space.vault, autoReviews: false });

const mark = async (app, event) =>
  (await until(event, () => app.marks().find((m) => m.event === event && m.at >= app.started))).at - app.started;
const memoryRow = (m) =>
  `${m.privateWorkingSet.toFixed(0)} MB private working set in ${m.processes} processes (logme.exe itself ${m.ownPrivateWorkingSet.toFixed(1)} MB), ${m.privateBytes.toFixed(0)} MB private bytes`;

try {
  const shown = [];
  const ready = [];
  for (let i = 0; i < RUNS; i++) {
    const app = await launch(space, { debug: false });
    try {
      shown.push(await mark(app, "main-shown"));
      ready.push(await mark(app, "dashboard-ready"));
      await mark(app, "capture-ready");
      if (i === RUNS - 1) {
        await sleep(SETTLE);
        report("Idle memory, main window open", memoryRow(await memory(app.pid)));
      }
    } finally {
      await app.stop();
    }
  }
  report("Start to dashboard, first run with a new WebView2 profile", ms(ready[0]));
  report("Start to window visible, later runs", spread(shown.slice(1)));
  report("Start to dashboard with data, later runs", spread(ready.slice(1)));

  let app = await launch(space, { debug: false, args: ["--hidden"] });
  try {
    await mark(app, "capture-ready");
    await sleep(SETTLE);
    report("Idle memory, in the tray", memoryRow(await memory(app.pid)));
    const opened = [];
    for (let i = 0; i < 10; i++) {
      const before = app.marks().length;
      const pressed = await pressShortcut();
      opened.push((await until("capture window", () => app.marks().slice(before).find((m) => m.event === "capture-shown"))).at - pressed);
      await pressShortcut(); // Hides it again.
      await sleep(150);
    }
    report("Shortcut pressed to capture window shown", spread(opened));
  } finally {
    await app.stop();
  }
  app = await launch(space);
  try {
    const page = await app.page("/");
    await page.sees("Active projects");
    const command = await page.eval(`(async () => {
      const times = [];
      for (let i = 0; i < 60; i++) {
        const start = performance.now();
        await window.__TAURI_INTERNALS__.invoke("capture", { entry: { text: "Measured entry " + i, project: "PostGIS Migration", category: "Automation", tags: [] } });
        times.push(performance.now() - start);
        await new Promise((r) => setTimeout(r, 60));
      }
      return times;
    })()`);
    report("Save: command call until the entry is on disk", spread(command));
    const form = await page.eval(`(async () => {
      const area = document.querySelector("textarea");
      const times = [];
      for (let i = 0; i < 30; i++) {
        area.value = "Typed entry " + i;
        area.dispatchEvent(new Event("input", { bubbles: true }));
        await new Promise((r) => setTimeout(r, 150));
        const start = performance.now();
        area.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", ctrlKey: true, bubbles: true, cancelable: true }));
        while (area.value) {
          await new Promise((r) => { const c = new MessageChannel(); c.port1.onmessage = r; c.port2.postMessage(0); });
          if (performance.now() - start > 5000) throw new Error("The form did not save");
        }
        times.push(performance.now() - start);
      }
      return times;
    })()`);
    report("Save: Ctrl+Enter until the form is clear again", spread(form));
    const search = await page.eval(`(async () => {
      const times = [];
      for (let i = 0; i < 10; i++) {
        const start = performance.now();
        await window.__TAURI_INTERNALS__.invoke("logs", { query: "topology", skip: 0 });
        times.push(performance.now() - start);
      }
      return times;
    })()`);
    report(`Search across ${DAYS} daily logs`, spread(search));
  } finally {
    await app.stop();
  }

  console.log(`${cpus()[0].model.trim()}, ${(totalmem() / 2 ** 30).toFixed(0)} GB, Windows ${release()}, ${new Date().toISOString().slice(0, 10)}`);
  console.log(`logme.exe ${(statSync(EXE).size / 1048576).toFixed(1)} MB\n`);
  for (const [name, value] of rows) console.log(`| ${name} | ${value} |`);
} finally {
  await cleanup(space);
}
