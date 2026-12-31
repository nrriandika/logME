<script lang="ts">
  import { api } from "../lib/api";
  import { app, Resource, run } from "../lib/app.svelte";
  import { longDate, shortDate } from "../lib/dates";
  import { render } from "../lib/markdown";
  import Status from "../lib/Status.svelte";

  let { date }: { date: string | undefined } = $props();

  let typed = $state("");
  let query = $state("");
  let pages = $state(1);
  $effect(() => {
    const next = typed;
    const timer = setTimeout(() => {
      if (next !== query) pages = 1;
      query = next;
    }, 150);
    return () => clearTimeout(timer);
  });

  const list = new Resource(async () => {
    const [q, count] = [query, pages];
    const loaded = await Promise.all(Array.from({ length: count }, (_, n) => api.logs(q, n * 60)));
    return { rows: loaded.flatMap((p) => p.rows), more: loaded.at(-1)?.more ?? false };
  });
  const selected = $derived(date ?? list.value?.rows[0]?.date);
  const note = new Resource(async () => {
    const day = selected;
    return { day, text: day ? await api.dayText(day) : null };
  });

  /** Arrow keys move between days. */
  function onkeydown(e: KeyboardEvent) {
    const move = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (!move || !(e.currentTarget instanceof HTMLElement)) return;
    const links = [...e.currentTarget.querySelectorAll("a")];
    const next = links[links.indexOf(document.activeElement as HTMLAnchorElement) + move];
    if (next) {
      e.preventDefault();
      next.focus();
      next.click();
    }
  }
</script>

<header><h1>Logs</h1></header>
<div class="columns">
  <section class="stack">
    <label>
      <span>Search all logs</span>
      <input type="search" bind:value={typed} autocomplete="off" />
    </label>
    <Status data={list}>
      {#snippet children(page)}
        {#if page.rows.length}
          <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
          <nav aria-label="Days" {onkeydown}>
            {#each page.rows as row (row.date)}
              <a href="#logs/{row.date}" aria-current={row.date === selected ? "page" : undefined}>
                <span class="row spread">
                  <span class="mono">{row.date}</span>
                  <span class="muted">{shortDate(row.date).split(" ")[0]} {row.entries}<span class="sr"> entries</span></span>
                </span>
                {#each row.matches as match, i (i)}<span class="match muted">{match}</span>{/each}
              </a>
            {/each}
          </nav>
          {#if page.more}<button onclick={() => pages++}>Show older days</button>{/if}
        {:else}
          <p class="muted">{query ? `No log contains "${query}".` : "No logs yet. Capture an entry on the Today screen."}</p>
        {/if}
      {/snippet}
    </Status>
  </section>

  <article class="stack">
    <Status data={note}>
      {#snippet children({ day, text })}
        {#if day}
          <div class="row spread">
            <h2>{longDate(day)}</h2>
            <div class="row">
              <a href="#reviews/daily/{day}">Review this day</a>
              <button onclick={() => run(() => api.open({ type: "review", kind: "daily", date: day }))} disabled={text === null && day !== app.ui!.today}>
                Open in Obsidian
              </button>
            </div>
          </div>
          {#if text === null}
            <p class="muted">There is no log for this day.</p>
          {:else}
            <!-- The note repeats the date as its own title, which is already shown above. -->
            <div class="note">{@html render(text.replace(/^# .*$/m, ""), 1)}</div>
          {/if}
        {/if}
      {/snippet}
    </Status>
  </article>
</div>

<style>
  .columns {
    display: grid;
    grid-template-columns: 15rem minmax(0, 1fr);
    gap: 2rem 3rem;
    align-items: start;
  }
  nav {
    max-height: calc(100vh - 13rem);
    overflow-y: auto;
    border-top: 1px solid var(--line);
  }
  nav a {
    display: block;
    padding: 0.4rem 0.5rem;
    border-bottom: 1px solid var(--line);
    color: inherit;
    text-decoration: none;
  }
  nav a:focus-visible {
    outline-offset: -2px;
  }
  nav a:hover {
    background: var(--hover);
  }
  nav a[aria-current] {
    background: var(--hover);
    font-weight: 600;
  }
  .match {
    display: block;
    overflow: hidden;
    font-size: 0.857rem;
    font-weight: 400;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  @media (max-width: 820px) {
    .columns {
      grid-template-columns: minmax(0, 1fr);
    }
    nav {
      max-height: 14rem;
    }
  }
</style>
