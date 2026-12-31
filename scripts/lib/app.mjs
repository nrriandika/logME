// Starts the real application on a temporary vault and drives its windows through the
// WebView2 debugging protocol. Never uses the settings or vault of the current user.
import { execFile, spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { promisify } from "node:util";

export const EXE = resolve(process.env.LOGME_EXE ?? "target/release/logme.exe");
/** Not a shortcut anyone is likely to use, because tests press it for real. */
export const TEST_SHORTCUT = "Ctrl+Alt+Shift+F11";
export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

export async function until(what, check, timeout = 10_000) {
  const end = Date.now() + timeout;
  for (;;) {
    const value = await check();
    if (value) return value;
    if (Date.now() > end) throw new Error(`Timed out waiting for ${what}`);
    await sleep(25);
  }
}

const freePort = () =>
  new Promise((done) => {
    const server = createServer().listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      server.close(() => done(port));
    });
  });

export function workspace() {
  const root = mkdtempSync(join(tmpdir(), "logme-test-"));
  const vault = join(root, "vault");
  mkdirSync(join(vault, ".obsidian"), { recursive: true });
  return { root, vault, config: join(root, "config"), perf: join(root, "perf.jsonl") };
}

export async function cleanup({ root }) {
  // The WebView2 processes release their files a moment after the application ends.
  for (let i = 0; i < 40; i++) {
    try {
      return rmSync(root, { recursive: true, force: true });
    } catch {
      await sleep(250);
    }
  }
}

export function writeSettings(space, settings) {
  mkdirSync(space.config, { recursive: true });
  writeFileSync(join(space.config, "settings.json"), JSON.stringify({ shortcut: TEST_SHORTCUT, ...settings }));
}

export async function launch(space, { debug = true, args = [] } = {}) {
  if (!existsSync(EXE)) throw new Error(`${EXE} is missing. Run "npm run tauri build" first.`);
  const port = debug ? await freePort() : 0;
  const env = { ...process.env, LOGME_CONFIG_DIR: space.config, LOGME_PERF_LOG: space.perf };
  if (debug) env.WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = `--remote-debugging-port=${port}`;
  const started = Date.now();
  const child = spawn(EXE, args, { env, stdio: "ignore" });
  let running = true;
  const exited = new Promise((done) => child.once("exit", () => done((running = false))));
  const targets = async () => {
    try {
      return await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    } catch {
      return [];
    }
  };
  return {
    pid: child.pid,
    started,
    targets,
    isRunning: () => running,
    page: async (file) => {
      const find = async () => (await targets()).find((t) => t.type === "page" && new URL(t.url).pathname === file);
      return new Page(await until(`page ${file}`, find)).open();
    },
    /** What the close button does. */
    closeMainWindow: () => powershell(`(Get-Process -Id ${child.pid}).CloseMainWindow()`),
    marks: () => (existsSync(space.perf) ? readFileSync(space.perf, "utf8").trim().split("\n").map((l) => JSON.parse(l)) : []),
    /** Also waits for the WebView2 processes: a new start on the same profile waits for them. */
    stop: async () => {
      child.kill();
      await exited;
      await powershell(`
        $filter = "Name = 'msedgewebview2.exe'"
        for ($i = 0; $i -lt 60; $i++) {
          $left = Get-CimInstance Win32_Process -Filter $filter | Where-Object { $_.CommandLine -like '*${basename(space.root)}*' }
          if (-not $left) { break }
          Start-Sleep -Milliseconds 100
        }`);
    },
  };
}

export class Page {
  problems = [];
  #id = 0;
  #waiting = new Map();

  constructor(target) {
    this.socket = new WebSocket(target.webSocketDebuggerUrl);
  }

  async open() {
    await new Promise((ok, fail) => {
      this.socket.onopen = ok;
      this.socket.onerror = fail;
    });
    this.socket.onmessage = ({ data }) => {
      const message = JSON.parse(data);
      if (message.id) {
        const { ok, fail } = this.#waiting.get(message.id);
        this.#waiting.delete(message.id);
        message.error ? fail(new Error(message.error.message)) : ok(message.result);
      } else if (message.method === "Runtime.exceptionThrown") {
        this.problems.push(message.params.exceptionDetails.exception?.description ?? message.params.exceptionDetails.text);
      } else if (message.method === "Log.entryAdded" && message.params.entry.level === "error") {
        this.problems.push(message.params.entry.text);
      } else if (message.method === "Runtime.consoleAPICalled" && ["error", "warning"].includes(message.params.type)) {
        this.problems.push(message.params.args.map((a) => a.value ?? a.description).join(" "));
      }
    };
    await this.send("Runtime.enable");
    await this.send("Log.enable");
    return this;
  }

  send(method, params = {}) {
    const id = ++this.#id;
    this.socket.send(JSON.stringify({ id, method, params }));
    return new Promise((ok, fail) => this.#waiting.set(id, { ok, fail }));
  }

  async eval(expression) {
    const { result, exceptionDetails } = await this.send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
    return result.value;
  }

  text = () => this.eval("document.body?.innerText ?? ''");
  sees = (text) => until(`"${text}" on screen`, async () => (await this.text()).includes(text));
  gone = (text) => until(`"${text}" to disappear`, async () => !(await this.text()).includes(text));

  /** Clicks with real mouse events at the element's position, so a covered or disabled control fails. */
  async click(name, role = "button") {
    const point = await until(`${role} "${name}"`, () =>
      this.eval(`(() => {
        const selector = { button: "button", link: "a", check: "input[type=checkbox],input[type=radio]", summary: "summary" }[${JSON.stringify(role)}];
        const label = (e) => (e.getAttribute("aria-label") ?? e.closest("label")?.innerText ?? e.innerText).trim();
        const all = [...document.querySelectorAll(selector)].filter((e) => !e.disabled && e.getClientRects().length);
        const el = all.find((e) => label(e) === ${JSON.stringify(name)}) ?? all.find((e) => label(e).startsWith(${JSON.stringify(name)}));
        if (!el) return null;
        el.scrollIntoView({ block: "center" });
        const r = el.getBoundingClientRect();
        const [x, y] = [r.x + r.width / 2, r.y + r.height / 2];
        const hit = document.elementFromPoint(x, y);
        return el.contains(hit) || el.closest("label")?.contains(hit) ? { x, y } : null;
      })()`),
    );
    for (const type of ["mousePressed", "mouseReleased"]) {
      await this.send("Input.dispatchMouseEvent", { type, ...point, button: "left", clickCount: 1 });
    }
  }

  /** Focus a field by its label and replace its content by typing. */
  async fill(label, text) {
    await until(`field "${label}"`, () =>
      this.eval(`(() => {
        const l = [...document.querySelectorAll("label")].find((l) => l.textContent.trim().startsWith(${JSON.stringify(label)}));
        const field = l && (l.control ?? l.querySelector("input,textarea"));
        if (!field) return false;
        field.focus(); field.select();
        return document.activeElement === field;
      })()`),
    );
    await this.type(text);
  }

  type = (text) => this.send("Input.insertText", { text });

  async select(label, option) {
    await this.eval(`(() => {
      const l = [...document.querySelectorAll("label")].find((l) => l.control?.tagName === "SELECT" && l.textContent.trim().startsWith(${JSON.stringify(label)}));
      const field = l.control;
      field.value = [...field.options].find((o) => o.text === ${JSON.stringify(option)}).value;
      field.dispatchEvent(new Event("change", { bubbles: true }));
    })()`);
  }

  async key(key, { ctrl = false, alt = false, shift = false, code = key, vk = key.toUpperCase().charCodeAt(0) } = {}) {
    const modifiers = (alt ? 1 : 0) | (ctrl ? 2 : 0) | (shift ? 8 : 0);
    // A form is only submitted by an Enter that carries its character, as real ones do.
    const text = key === "Enter" && !modifiers ? { text: "\r" } : {};
    for (const type of ["keyDown", "keyUp"]) {
      await this.send("Input.dispatchKeyEvent", { type, key, code, modifiers, windowsVirtualKeyCode: vk, ...text });
    }
  }

  async screenshot(file) {
    const { data } = await this.send("Page.captureScreenshot", { format: "png" });
    writeFileSync(file, Buffer.from(data, "base64"));
  }

  close() {
    this.socket.close();
  }
}

const run = promisify(execFile);
const powershell = (script) => run("powershell", ["-NoProfile", "-NonInteractive", "-Command", script]).then((r) => r.stdout.trim());

let keyboard;
/** Press the test shortcut at the operating system level. Returns the time it was sent. */
export async function pressShortcut() {
  if (!keyboard) {
    // One PowerShell for all presses, because starting it takes longer than what is measured.
    const child = spawn("powershell", ["-NoProfile", "-NonInteractive", "-Command", `
      $k = Add-Type -PassThru -Name K -Namespace W -MemberDefinition '[DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);'
      while ($null -ne [Console]::In.ReadLine()) {
        $now = [DateTimeOffset]::Now.ToUnixTimeMilliseconds()
        foreach ($c in 0x11, 0x12, 0x10, 0x7A) { $k::keybd_event($c, 0, 0, [UIntPtr]::Zero) }
        foreach ($c in 0x7A, 0x10, 0x12, 0x11) { $k::keybd_event($c, 0, 2, [UIntPtr]::Zero) }
        [Console]::Out.WriteLine($now)
      }`], { stdio: ["pipe", "pipe", "inherit"] });
    keyboard = { child, lines: createInterface({ input: child.stdout })[Symbol.asyncIterator]() };
    child.unref();
    child.stdin.unref();
    child.stdout.unref();
  }
  keyboard.child.stdout.ref();
  keyboard.child.stdin.write("press\n");
  const { value } = await keyboard.lines.next();
  keyboard.child.stdout.unref();
  return Number(value);
}

/** Memory of the application and the WebView2 processes it started, in MB. */
export async function memory(pid) {
  const json = await powershell(`
    $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name
    $ids = @(${pid}); $i = 0
    while ($i -lt $ids.Count) { $ids += @($all | Where-Object { $_.ParentProcessId -eq $ids[$i] } | ForEach-Object { $_.ProcessId }); $i++ }
    $perf = Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess }
    ConvertTo-Json -Compress @($perf | ForEach-Object { [pscustomobject]@{ name = $_.Name; privateWorkingSet = [int64]$_.WorkingSetPrivate; workingSet = [int64]$_.WorkingSet; privateBytes = [int64]$_.PrivateBytes } })`);
  const processes = [JSON.parse(json)].flat();
  const total = (key, list = processes) => list.reduce((sum, p) => sum + p[key], 0) / 1048576;
  return {
    processes: processes.length,
    privateWorkingSet: total("privateWorkingSet"),
    ownPrivateWorkingSet: total("privateWorkingSet", processes.filter((p) => p.name.startsWith("logme"))),
    privateBytes: total("privateBytes"),
  };
}
