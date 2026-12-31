<script lang="ts">
  import { onMount } from "svelte";
  import { api, type Saved } from "../lib/api";
  import AddItem from "../lib/AddItem.svelte";
  import { app, notify, refresh, Resource, run } from "../lib/app.svelte";
  import CaptureForm from "../lib/CaptureForm.svelte";
  import { longDate, shortDate, weekday } from "../lib/dates";
  import EntryList from "../lib/EntryList.svelte";
  import Status from "../lib/Status.svelte";
  import TaskList from "../lib/TaskList.svelte";

  let { focusCapture }: { focusCapture: number } = $props();

  const data = new Resource(api.dashboard);
  let form: CaptureForm;
  const active = $derived(data.value?.projects.filter((p) => !p.archived) ?? []);
  const tasks = $derived(
    data.value?.today.tasks.filter((t) => !t.forTomorrow && (t.status === "open" || t.status === "done")) ?? [],
  );
  const most = $derived(Math.max(1, ...(data.value?.week.map(([, n]) => n) ?? [])));

  onMount(() => form.focus());
  $effect(() => {
    if (focusCapture) form.focus();
  });
  let marked = false;
  $effect(() => {
    if (data.value && !marked) {
      marked = true;
      requestAnimationFrame(() => api.mark("dashboard-ready"));
    }
  });

  function onsaved(saved: Saved) {
    if (saved.inboxReason) notify(`Saved to the Inbox folder instead of today's log. ${saved.inboxReason}`, true);
    else notify(saved.duplicate ? "Already saved a moment ago." : `Saved at ${saved.time}.`);
    form.focus();
    refresh();
  }
</script>

<header class="row spread">
  <h1>{longDate(app.ui!.today)}</h1>
  <button onclick={() => run(() => api.open({ type: "review", kind: "daily", date: app.ui!.today }))}>
    Open log in Obsidian
  </button>
</header>

<section class="capture" aria-label="Quick capture">
  <CaptureForm bind:this={form} draft="today-draft" version={app.version} {onsaved} />
</section>

<Status {data}>
  {#snippet children(d)}
    {#if d.unreadable.length}
      <p class="warn" role="alert">
        These logs could not be read and are left out: {d.unreadable.map(shortDate).join(", ")}
      </p>
    {/if}
    <div class="columns">
      <div class="sections">
        <section class="stack">
          <h2>Priorities</h2>
          {#if tasks.length}<TaskList {tasks} />{:else}<p class="muted">No tasks for today yet.</p>{/if}
          <AddItem date={app.ui!.today} section="Today's Priorities" label="Add a task" task projects={active.map((p) => p.name)} />
        </section>

        {#if d.unfinished.length}
          <section class="stack">
            <div class="row spread">
              <h2>Unfinished from earlier days</h2>
              <button
                onclick={() =>
                  run(api.carryOver, (n) => (n === 1 ? "Moved 1 task to today." : `Moved ${n} tasks to today.`))}
              >
                Move to today
              </button>
            </div>
            <TaskList tasks={d.unfinished} dated />
          </section>
        {/if}

        <section class="stack">
          <h2>Activity</h2>
          {#if d.today.entries.length}
            <EntryList entries={d.today.entries.toReversed()} />
          {:else}
            <p class="muted">Nothing recorded today yet. Your first entry creates the log.</p>
          {/if}
        </section>

        {#if d.recent.length}
          <section class="stack">
            <h2>Earlier</h2>
            <EntryList entries={d.recent} dated />
          </section>
        {/if}
      </div>

      <aside class="sections" aria-label="This week">
        <section class="stack">
          <h2>Entries this week</h2>
          <ol class="plain week">
            {#each d.week as [date, count] (date)}
              <li class={{ today: date === d.today.date }} title="{shortDate(date)}: {count}">
                <span class="count">{count || ""}<span class="sr">{count ? " entries" : "No entries"}</span></span>
                <span class="bar" style:height="{(count / most) * 48}px"></span>
                <span class="name">{weekday(date)}</span>
              </li>
            {/each}
          </ol>
          {#if d.weekCategories.length}
            <table>
              <tbody>
                {#each d.weekCategories as c (c.name)}
                  <tr><td>{c.name}</td><td class="number">{c.count}</td></tr>
                {/each}
              </tbody>
            </table>
          {/if}
        </section>

        <section class="stack">
          <h2>Active projects</h2>
          {#if active.length}
            <ul class="plain projects">
              {#each active.toSorted((a, b) => (b.lastEntry ?? "").localeCompare(a.lastEntry ?? "")).slice(0, 8) as p (p.name)}
                <li>
                  <span>{p.name}</span>
                  <span class="muted">
                    {p.openTasks ? `${p.openTasks} open, ` : ""}{p.lastEntry ? shortDate(p.lastEntry) : "no entries in 30 days"}
                  </span>
                </li>
              {/each}
            </ul>
          {:else}
            <p class="muted">A project is added when you use its name in an entry.</p>
          {/if}
        </section>
      </aside>
    </div>
  {/snippet}
</Status>

<style>
  .capture {
    padding: 0.875rem 1rem 1rem;
    border: 1px solid var(--line);
    border-radius: 4px;
    background: var(--surface);
  }
  .columns {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 15rem;
    gap: 2rem 3rem;
  }
  @media (max-width: 820px) {
    .columns {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  .week {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    text-align: center;
    font-size: 0.857rem;
    color: var(--muted);
  }
  .week li {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: flex-end;
    min-height: 92px;
  }
  .count {
    color: var(--ink);
    font-variant-numeric: tabular-nums;
  }
  .bar {
    width: 18px;
    border-radius: 3px 3px 0 0;
    background: var(--accent);
  }
  .name {
    width: 100%;
    border-top: 1px solid var(--line);
    padding-top: 2px;
  }
  .today .name {
    color: var(--ink);
    font-weight: 600;
  }
  .projects li {
    padding: 0.375rem 0;
    border-bottom: 1px solid var(--line);
  }
  .projects span {
    display: block;
    overflow-wrap: anywhere;
  }
  .projects .muted {
    font-size: 0.857rem;
  }
</style>
