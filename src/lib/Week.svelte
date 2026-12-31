<script lang="ts">
  import type { Dashboard } from "./api";
  import { categoryColor } from "./app.svelte";
  import { shortDate, weekday } from "./dates";
  import Empty from "./Empty.svelte";

  let { data }: { data: Dashboard } = $props();

  const SHOWN = 5;
  let all = $state(false);
  const counts = $derived(data.week.map(([, n]) => n));
  const total = $derived(counts.reduce((sum, n) => sum + n, 0));
  const most = $derived(Math.max(1, ...counts));
  const days = $derived(counts.filter(Boolean).length);
  const stats = $derived([
    [total, total === 1 ? "entry" : "entries"],
    [days, days === 1 ? "active day" : "active days"],
    [data.weekProjects, data.weekProjects === 1 ? "project" : "projects"],
  ]);
  const recent = $derived(
    data.projects
      .filter((p) => !p.archived && (p.lastEntry || p.openTasks))
      .toSorted((a, b) => (b.lastEntry ?? "").localeCompare(a.lastEntry ?? ""))
      .slice(0, 6),
  );
</script>

<section class="stack">
  <h2>This week</h2>
  <ul class="plain stats">
    {#each stats as [value, label] (label)}<li><strong>{value}</strong> <span class="muted small label">{label}</span></li>{/each}
  </ul>
  <ol class="plain week" aria-label="Entries per day">
    {#each data.week as [date, count] (date)}
      <li class={{ today: date === data.today.date }} title="{shortDate(date)}: {count}">
        <span class="count">{count || ""}<span class="sr">{count ? " entries" : "No entries"}</span></span>
        <span class="bar" style:height="{(count / most) * 44}px"></span>
        <span class="name">{weekday(date)}</span>
      </li>
    {/each}
  </ol>
</section>

{#if data.weekCategories.length}
  <section class="stack">
    <h2>Categories this week</h2>
    <ul class="plain categories">
      {#each all ? data.weekCategories : data.weekCategories.slice(0, SHOWN) as c (c.name)}
        <li style:--color={categoryColor(c.name)} title="{Math.round((c.count / total) * 100)}% of this week's entries">
          <span>{c.name}</span>
          <span class="number">{c.count}</span>
          <span class="share"><span style:width="{(c.count / total) * 100}%"></span></span>
        </li>
      {/each}
    </ul>
    {#if data.weekCategories.length > SHOWN}
      <div>
        <button class="quiet more" onclick={() => (all = !all)}>
          {all ? "Show fewer" : `Show all ${data.weekCategories.length}`}
        </button>
      </div>
    {/if}
  </section>
{/if}

<section class="stack">
  <h2>Recent projects</h2>
  {#if recent.length}
    <ul class="plain projects">
      {#each recent as p (p.name)}
        <li>
          <span>{p.name}</span>
          <span class="muted small">
            {p.lastEntry ? shortDate(p.lastEntry) : "No entries in 30 days"}{p.openTasks ? `, ${p.openTasks} open` : ""}
          </span>
        </li>
      {/each}
    </ul>
  {:else}
    <Empty icon="projects">A project appears here when you use its name in an entry.</Empty>
  {/if}
</section>

<style>
  .stats {
    display: grid;
    grid-template-columns: repeat(3, auto);
    justify-content: space-between;
  }
  .stats strong {
    display: block;
    font-size: var(--text-lg);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .week {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    text-align: center;
    font-size: var(--text-sm);
    color: var(--muted);
  }
  .week li {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: flex-end;
    min-height: 84px;
  }
  .count {
    font-variant-numeric: tabular-nums;
  }
  .bar {
    width: 18px;
    border-radius: 4px 4px 0 0;
    background: color-mix(in srgb, var(--accent) 65%, var(--bg));
  }
  .name {
    width: 100%;
    padding-top: 2px;
    border-top: 1px solid var(--line);
  }
  .today .bar {
    background: var(--accent);
  }
  .today .count,
  .today .name {
    color: var(--ink);
    font-weight: 600;
  }
  .today .name {
    border-color: var(--accent);
  }
  .categories {
    display: grid;
    gap: 0.375rem;
    font-size: var(--text-sm);
  }
  .categories li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 1px 0.5rem;
    overflow-wrap: anywhere;
  }
  .share {
    grid-column: 1 / -1;
    height: 4px;
    border-radius: 2px;
    background: var(--hover);
  }
  .share span {
    display: block;
    height: 100%;
    border-radius: 2px;
    background: var(--color);
  }
  .more {
    margin-left: -0.5rem;
    font-size: var(--text-sm);
  }
  .projects {
    display: grid;
    gap: calc(var(--row) + 0.25rem);
  }
  .projects span {
    display: block;
    overflow-wrap: anywhere;
  }
</style>
