<script lang="ts">
  import { onMount } from "svelte";
  import { api, type Saved } from "../lib/api";
  import AddItem from "../lib/AddItem.svelte";
  import { app, notify, refresh, Resource, run } from "../lib/app.svelte";
  import CaptureForm from "../lib/CaptureForm.svelte";
  import { longDate, shortDate } from "../lib/dates";
  import { editedIn, editing } from "../lib/editing.svelte";
  import Empty from "../lib/Empty.svelte";
  import EntryEditor from "../lib/EntryEditor.svelte";
  import EntryList from "../lib/EntryList.svelte";
  import Icon from "../lib/Icon.svelte";
  import Status from "../lib/Status.svelte";
  import TaskList from "../lib/TaskList.svelte";
  import Week from "../lib/Week.svelte";

  let { focusCapture }: { focusCapture: number } = $props();

  const data = new Resource(api.dashboard);
  let form: CaptureForm;
  const active = $derived(data.value?.projects.filter((p) => !p.archived) ?? []);
  const tasks = $derived(
    data.value?.today.tasks.filter((t) => !t.forTomorrow && (t.status === "open" || t.status === "done")) ?? [],
  );
  /** An entry that is being edited but is no longer in a list, because the file changed. */
  const adrift = $derived(
    data.value && editing.entry && !editedIn([...data.value.today.entries, ...data.value.recent]) ? editing.entry : undefined,
  );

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
    else notify(saved.duplicate ? "Already saved a moment ago." : `Saved to vault at ${saved.time}.`);
    form.focus();
    refresh();
  }
</script>

<header class="row spread">
  <h1>{longDate(app.ui!.today)}</h1>
  <button onclick={() => run(() => api.open({ type: "review", kind: "daily", date: app.ui!.today }))}>
    <Icon name="open" />Open log in Obsidian
  </button>
</header>

<section aria-label="Quick capture">
  <CaptureForm bind:this={form} draft="today-draft" shape="box" version={app.version} {onsaved} />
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
          {#if tasks.length}<TaskList {tasks} />{:else}<Empty icon="reviews">No tasks for today yet. Add the first one below.</Empty>{/if}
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

        {#if adrift}
          <section class="stack">
            <p class="warn" role="alert">This entry was changed or moved outside logME. Copy your text before you close it.</p>
            <EntryEditor entry={adrift} />
          </section>
        {/if}

        <section class="stack">
          <h2>Activity</h2>
          {#if d.today.entries.length}
            <EntryList entries={d.today.entries.toReversed()} />
          {:else}
            <Empty icon="logs">Nothing recorded today yet. Your first entry creates the log.</Empty>
          {/if}
        </section>

        {#if d.recent.length}
          <section class="stack">
            <h2>Earlier</h2>
            <EntryList entries={d.recent} dated />
          </section>
        {/if}
      </div>

      <aside class="sections" aria-label="This week"><Week data={d} /></aside>
    </div>
  {/snippet}
</Status>

<style>
  .columns {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 14.5rem;
    gap: var(--section) 2.5rem;
  }
  aside {
    /* Wide windows leave room beside each other once the columns are stacked. */
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 14rem), 1fr));
  }
  @media (max-width: 820px) {
    .columns {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
