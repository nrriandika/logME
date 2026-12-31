<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import { api, type Kind } from "./lib/api";
  import { app, refresh, run } from "./lib/app.svelte";
  import { isDate } from "./lib/dates";
  import Icon from "./lib/Icon.svelte";
  import VaultPicker from "./lib/VaultPicker.svelte";
  import Logs from "./views/Logs.svelte";
  import Projects from "./views/Projects.svelte";
  import Reviews from "./views/Reviews.svelte";
  import Settings from "./views/Settings.svelte";
  import Today from "./views/Today.svelte";

  const SCREENS = ["today", "logs", "projects", "reviews", "settings"] as const;
  const title = (screen: string) => screen.charAt(0).toUpperCase() + screen.slice(1);

  let hash = $state(location.hash);
  let focusCapture = $state(0);
  const route = $derived(hash.replace(/^#/, "").split("/"));
  const screen = $derived(SCREENS.find((s) => s === route[0]) ?? "today");
  const kind = $derived((["daily", "weekly", "monthly"].includes(route[1]!) ? route[1] : "weekly") as Kind);

  const collapsed = $derived(!!app.ui?.settings.sidebarCollapsed);
  const toggleSidebar = () => run(() => api.savePreferences({ sidebarCollapsed: !collapsed }));

  $effect(() => {
    document.documentElement.dataset.density = app.ui?.settings.density ?? "default";
  });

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
    } else if (e.key === "b" && app.ui && !app.ui.vaultError) toggleSidebar();
    else return;
    e.preventDefault();
  }
</script>

<svelte:window {onkeydown} onhashchange={() => (hash = location.hash)} />

{#if app.ui}
  <div class="shell">
    {#if !app.ui.vaultError}
      <nav aria-label="Main" class={{ collapsed }}>
        {#each SCREENS as name, i (name)}
          <a
            href="#{name}"
            aria-label={title(name)}
            aria-current={name === screen ? "page" : undefined}
            title="{title(name)} (Ctrl+{i + 1})"
          >
            <Icon {name} /><span>{title(name)}</span><kbd>Ctrl+{i + 1}</kbd>
          </a>
        {/each}
        <div class="foot">
          <p class="muted small">Capture from anywhere<br /><kbd>{app.ui.settings.shortcut}</kbd></p>
          <button
            class="quiet"
            aria-label="Collapse sidebar"
            aria-pressed={collapsed}
            title="{collapsed ? 'Expand' : 'Collapse'} sidebar (Ctrl+B)"
            onclick={toggleSidebar}><Icon name="sidebar" /><span>Collapse</span></button
          >
        </div>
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
    <span class={app.notice.error ? "error" : "ok"}><Icon name={app.notice.error ? "alert" : "check"} /></span>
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
    flex: 0 0 11.5rem;
    flex-direction: column;
    gap: 2px;
    height: 100vh;
    padding: 1rem 0.625rem 0.75rem;
    border-right: 1px solid var(--line);
  }
  nav a,
  .foot button {
    display: flex;
    align-items: center;
    gap: 0.625rem;
    min-height: var(--control);
    padding: 0 0.5rem;
    border-radius: var(--radius);
    color: var(--muted);
    text-decoration: none;
  }
  nav a:hover {
    background: var(--hover);
    color: var(--ink);
  }
  nav a[aria-current] {
    background: var(--selected);
    color: var(--ink);
    font-weight: 600;
  }
  nav a[aria-current] :global(svg) {
    color: var(--accent);
  }
  nav kbd {
    font-weight: 400;
  }
  nav a kbd {
    margin-left: auto;
    border-color: transparent;
  }
  .foot {
    display: grid;
    gap: 0.75rem;
    margin-top: auto;
  }
  .foot p {
    padding: 0 0.5rem;
  }
  .foot button {
    justify-content: start;
  }
  .collapsed {
    flex-basis: 3.5rem;
  }
  .collapsed a,
  .collapsed .foot button {
    justify-content: center;
    padding: 0;
  }
  .collapsed :is(span, kbd, p) {
    display: none;
  }
  main {
    display: grid;
    flex: 1;
    gap: 1.25rem;
    align-content: start;
    min-width: 0;
    max-width: 72rem;
    padding: 1.25rem 2rem 4rem;
  }
  .setup {
    max-width: 34rem;
    gap: 1rem;
    padding-top: 3rem;
  }
  .notice {
    position: fixed;
    right: 1rem;
    bottom: 1rem;
    max-width: min(30rem, calc(100vw - 2rem));
  }
  .notice:has(p) {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    padding: 0.375rem 0.75rem;
    border: 1px solid var(--field);
    border-radius: var(--radius-lg);
    background: var(--surface);
    /* It lies over the page, which nothing else does. */
    box-shadow: 0 2px 8px rgb(0 0 0 / 0.16);
  }
  .notice span {
    display: flex;
  }
  .notice p {
    overflow-wrap: anywhere;
  }
  .notice button {
    margin-left: 0.5rem;
  }
  .ok {
    color: var(--accent);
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
      padding: 0.375rem;
      border-right: 0;
      border-bottom: 1px solid var(--line);
    }
    nav a :global(svg),
    nav kbd,
    .foot {
      display: none;
    }
    /* There is room for the names here, so the sidebar setting does not apply. */
    nav a,
    .collapsed a {
      padding: 0 0.5rem;
    }
    .collapsed a span {
      display: inline;
    }
    main {
      width: 100%;
      padding: 1rem 1rem 4rem;
    }
  }
</style>
