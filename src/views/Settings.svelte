<script lang="ts">
  import { api, type Preferences } from "../lib/api";
  import { app, categoryColor, run } from "../lib/app.svelte";
  import NameList from "../lib/NameList.svelte";
  import VaultPicker from "../lib/VaultPicker.svelte";

  const ui = $derived(app.ui!);
  const s = $derived(ui.settings);
  let recording = $state(false);

  const save = (preferences: Preferences, text?: string) => run(() => api.savePreferences(preferences), () => text);

  const NAMED: Record<string, string> = { " ": "Space", ArrowUp: "Up", ArrowDown: "Down", ArrowLeft: "Left", ArrowRight: "Right" };

  const HOTKEYS = [
    ["Save the entry", "Ctrl+Enter"],
    ["Close quick capture and keep the text, or cancel editing", "Esc"],
    ["Write a new entry on Today", "Ctrl+N"],
    ["Today, Logs, Projects, Reviews, Settings", "Ctrl+1", "Ctrl+5"],
    ["Collapse or expand the sidebar", "Ctrl+B"],
    ["Previous or next day in Logs", "Up", "Down"],
  ] as const;

  function record(e: KeyboardEvent) {
    if (!recording) return;
    // Tab leaves the field as usual.
    if (e.key === "Tab") return void (recording = false);
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Escape") return void (recording = false);
    const letter = /^(?:Key|Digit)(.)$/.exec(e.code)?.[1];
    const key = letter ?? NAMED[e.key] ?? (/^F\d+$/.test(e.key) ? e.key : undefined);
    const modifiers = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift"].filter(Boolean);
    // Shift alone would take over ordinary typing in every program.
    if (!key || !(e.ctrlKey || e.altKey)) return;
    recording = false;
    const shortcut = [...modifiers, key].join("+");
    save({ shortcut }, `Quick capture opens with ${shortcut}.`);
  }
</script>

<header><h1>Settings</h1></header>
<div class="sections">
  <section class="stack">
    <h2>Vault</h2>
    {#key s.vault}<VaultPicker />{/key}
    {#if !ui.isObsidian}
      <p class="warn">
        This folder has no .obsidian folder. Notes are still saved there, but opening them in Obsidian works only after you
        open the folder as a vault.
      </p>
    {/if}
    <p class="muted">logME reads and writes only the {ui.folder} folder inside the vault.</p>
  </section>

  <section class="stack">
    <h2>Hotkeys</h2>
    {#if ui.shortcutError}<p class="error" role="alert">{ui.shortcutError}</p>{/if}
    <dl>
      <div>
        <dt>
          Open or close quick capture, from any program
          <span class="muted small">{recording ? "Include Ctrl or Alt. Esc cancels." : "Select the keys to change them."}</span>
        </dt>
        <dd>
          <button onclick={() => (recording = true)} onkeydown={record} onblur={() => (recording = false)}>
            {recording ? "Press the new shortcut" : s.shortcut}
          </button>
        </dd>
      </div>
      {#each HOTKEYS as [action, first, last] (action)}
        <div>
          <dt>{action}</dt>
          <dd><kbd>{first}</kbd>{#if last}<span class="muted small">{first === "Up" ? "or" : "to"}</span><kbd>{last}</kbd>{/if}</dd>
        </div>
      {/each}
    </dl>
  </section>

  <section class="stack">
    <h2>Behavior</h2>
    <label class="option">
      <input type="checkbox" checked={ui.autostart} onchange={(e) => save({ autostart: e.currentTarget.checked })} />
      <span>Start logME in the tray when I sign in to Windows</span>
    </label>
    <label class="option">
      <input type="checkbox" checked={s.autoCarryover} onchange={(e) => save({ autoCarryover: e.currentTarget.checked })} />
      <span>Move unfinished tasks to today with the first entry of the day</span>
    </label>
    <label class="option">
      <input type="checkbox" checked={s.autoReviews} onchange={(e) => save({ autoReviews: e.currentTarget.checked })} />
      <span>Create last week's and last month's review if they are missing</span>
    </label>
  </section>

  <fieldset class="stack">
    <legend>Theme</legend>
    <div class="row">
      {#each ["system", "light", "dark"] as theme (theme)}
        <label class="option">
          <input type="radio" name="theme" checked={s.theme === theme} onchange={() => save({ theme })} />
          <span>{{ system: "Same as Windows", light: "Light", dark: "Dark" }[theme]}</span>
        </label>
      {/each}
    </div>
  </fieldset>

  <fieldset class="stack">
    <legend>Density</legend>
    <div class="row">
      {#each ["compact", "default", "comfortable"] as density (density)}
        <label class="option">
          <input type="radio" name="density" checked={s.density === density} onchange={() => save({ density })} />
          <span>{{ compact: "Compact", default: "Default", comfortable: "Comfortable" }[density]}</span>
        </label>
      {/each}
    </div>
    <p class="muted">Compact shows more at once, Comfortable adds space between lines.</p>
  </fieldset>

  <section class="stack">
    <h2>Categories</h2>
    <p class="muted">Renaming keeps old logs as they are. Reviews count them under the new name.</p>
    <NameList
      items={s.categories}
      kind="category"
      icon="settings"
      empty="No active categories."
      add={api.addCategory}
      rename={api.renameCategory}
      archive={api.archiveCategory}
    >
      {#snippet mark(c)}<span class="mark" style:background={categoryColor(c.name)}></span>{/snippet}
    </NameList>
  </section>
</div>

<style>
  .sections {
    max-width: 40rem;
  }
  .sections > * + * {
    padding-top: var(--section);
    border-top: 1px solid var(--line);
  }
  .mark {
    width: 8px;
    height: 8px;
    border-radius: 2px;
  }
  .option {
    display: flex;
    align-items: center;
    gap: 0.625rem;
    min-height: 32px;
    margin-right: 1rem;
    cursor: pointer;
  }
  .option span {
    font-size: var(--text-md);
    color: var(--ink);
  }
  dl {
    margin: 0;
  }
  dl > div {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    min-height: var(--control);
  }
  dt .small {
    display: block;
  }
  dd {
    display: flex;
    flex: none;
    align-items: center;
    gap: 0.375rem;
    margin: 0;
  }
  fieldset {
    min-width: 0;
    margin: 0;
    padding: 0;
    border-width: 0;
    border-style: solid;
  }
  legend {
    float: left;
    width: 100%;
    padding: 0;
    font-weight: 600;
  }
</style>
