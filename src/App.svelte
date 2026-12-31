<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import type { Kind } from "./lib/api";
  import { app, refresh } from "./lib/app.svelte";
  import { isDate } from "./lib/dates";
  import VaultPicker from "./lib/VaultPicker.svelte";
  import Logs from "./views/Logs.svelte";
  import Projects from "./views/Projects.svelte";
  import Reviews from "./views/Reviews.svelte";
  import Settings from "./views/Settings.svelte";
  import Today from "./views/Today.svelte";

  const SCREENS = ["today", "logs", "projects", "reviews", "settings"];
  const title = (screen: string) => screen.charAt(0).toUpperCase() + screen.slice(1);

  let hash = $state(location.hash);
  let focusCapture = $state(0);
  const route = $derived(hash.replace(/^#/, "").split("/"));
  const screen = $derived(SCREENS.includes(route[0]!) ? route[0]! : "today");
  const kind = $derived((["daily", "weekly", "monthly"].includes(route[1]!) ? route[1] : "weekly") as Kind);

  onMount(() => {
    refresh();
    const changed = listen("vault-changed", refresh);
    // Covers a new day and a drive that was unplugged or reconnected meanwhile.
    addEventListener("focus", refresh);
    return () => {
      removeEventListener("focus", refresh);
      changed.then((stop) => stop());
    };
  });

  function onkeydown(e: KeyboardEvent) {
    if (!e.ctrlKey || e.altKey || e.shiftKey) return;
    const target = SCREENS[Number(e.key) - 1];
    if (target) location.hash = target;
    else if (e.key === "n") {
      location.hash = "today";
      focusCapture++;
    } else return;
    e.preventDefault();
  }
</script>

<svelte:window {onkeydown} onhashchange={() => (hash = location.hash)} />

{#if app.ui}
  <div class="shell">
    {#if !app.ui.vaultError}
      <nav aria-label="Main">
        {#each SCREENS as name, i (name)}
          <a href="#{name}" aria-current={name === screen ? "page" : undefined} title="Ctrl+{i + 1}">{title(name)}</a>
        {/each}
        <p class="muted keys">{app.ui.settings.shortcut} captures from anywhere</p>
      </nav>
    {/if}
    <main>
      {#if app.ui.vaultError}
        <div class="sections setup">
          <h1>{app.ui.settings.vault ? "Your vault is not available" : "Choose your Obsidian vault"}</h1>
          {#if app.ui.settings.vault}
            <p class="error" role="alert">{app.ui.vaultError.message}</p>
            <p>Reconnect the drive and try again, or choose another folder.</p>
            <div><button onclick={refresh}>Try again</button></div>
          {:else}
            <p>
              logME adds one folder, named logME, and never changes anything else in the vault. Everything stays on this
              computer.
            </p>
          {/if}
          <VaultPicker />
        </div>
      {:else if screen === "today"}
        <Today {focusCapture} />
      {:else if screen === "logs"}
        <Logs date={isDate(route[1]) ? route[1] : undefined} />
      {:else if screen === "projects"}
        <Projects />
      {:else if screen === "reviews"}
        <Reviews {kind} date={isDate(route[2]) ? route[2] : app.ui.today} />
      {:else}
        <Settings />
      {/if}
    </main>
  </div>
{/if}

<div class="notice" role="status">
  {#if app.notice}
    <p class={{ error: app.notice.error }}>{app.notice.text}</p>
    {#if app.notice.error}<button onclick={() => (app.notice = undefined)}>Dismiss</button>{/if}
  {/if}
</div>

<style>
  .shell {
    display: flex;
    min-height: 100vh;
  }
  nav {
    position: sticky;
    top: 0;
    display: flex;
    flex: 0 0 10rem;
    flex-direction: column;
    height: 100vh;
    padding: 1.25rem 0.75rem;
    border-right: 1px solid var(--line);
  }
  nav a {
    padding: 0.375rem 0.625rem;
    border-radius: 4px;
    color: inherit;
    text-decoration: none;
  }
  nav a:hover {
    background: var(--hover);
  }
  nav a[aria-current] {
    color: var(--accent);
    font-weight: 600;
  }
  .keys {
    margin-top: auto;
    padding: 0 0.625rem;
    font-size: 0.857rem;
  }
  main {
    display: grid;
    flex: 1;
    gap: 1.5rem;
    align-content: start;
    min-width: 0;
    max-width: 72rem;
    padding: 1.5rem 2rem 4rem;
  }
  .setup {
    max-width: 34rem;
    gap: 1rem;
    padding-top: 3rem;
  }
  .notice {
    position: fixed;
    right: 1.5rem;
    bottom: 1.5rem;
    max-width: min(30rem, calc(100vw - 3rem));
  }
  .notice:has(p) {
    display: flex;
    align-items: center;
    gap: 1rem;
    padding: 0.625rem 0.875rem;
    border: 1px solid var(--field);
    border-radius: 4px;
    background: var(--surface);
  }
  @media (max-width: 640px) {
    .shell {
      flex-direction: column;
    }
    nav {
      position: static;
      flex: none;
      flex-direction: row;
      flex-wrap: wrap;
      height: auto;
      padding: 0.5rem;
      border-right: 0;
      border-bottom: 1px solid var(--line);
    }
    .keys {
      display: none;
    }
    main {
      width: 100%;
      padding: 1rem 1rem 4rem;
    }
  }
</style>
