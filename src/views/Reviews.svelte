<script lang="ts">
  import { api, type Kind } from "../lib/api";
  import AddItem from "../lib/AddItem.svelte";
  import { app, notify, Resource, run } from "../lib/app.svelte";
  import { shortDate, step } from "../lib/dates";
  import Empty from "../lib/Empty.svelte";
  import Icon from "../lib/Icon.svelte";
  import { render } from "../lib/markdown";
  import Status from "../lib/Status.svelte";

  let { kind, date }: { kind: Kind; date: string } = $props();

  const KINDS: [Kind, string][] = [
    ["daily", "Daily"],
    ["weekly", "Weekly"],
    ["monthly", "Monthly"],
  ];
  const CURRENT = { daily: "Today", weekly: "This week", monthly: "This month" };
  const data = new Resource(() => api.preview(kind, date));
  let edited = $state<string>();
  let reflection = $state("");

  const go = (k: Kind, d: string) => (location.hash = `reviews/${k}/${d}`);
  const where = $derived(kind === "daily" ? "daily log" : `${kind} note`);

  async function write(id: string, replaceEdits: boolean) {
    edited = undefined;
    await run(
      () => api.writeReview(kind, date, replaceEdits),
      (outcome) => {
        if (outcome === "edited") {
          edited = id;
          return undefined;
        }
        return outcome === "unchanged" ? "The review was already up to date." : `Review saved to the ${where}.`;
      },
    );
  }

  async function reflect() {
    if (await run(() => api.reflect(kind, date, reflection))) {
      reflection = "";
      notify("Added under Reflection.");
    }
  }
</script>

<header><h1>Reviews</h1></header>
<div class="row spread">
  <div class="segments" role="group" aria-label="Review type">
    {#each KINDS as [k, label] (k)}
      <button aria-pressed={k === kind} onclick={() => go(k, date)}>{label}</button>
    {/each}
  </div>
  <div class="row" role="group" aria-label="Period">
    <button class="icon" aria-label="Previous" title="Previous" onclick={() => go(kind, step(kind, date, -1))}>
      <Icon name="previous" />
    </button>
    <button onclick={() => go(kind, app.ui!.today)}>{CURRENT[kind]}</button>
    <button class="icon" aria-label="Next" title="Next" onclick={() => go(kind, step(kind, date, 1))}><Icon name="next" /></button>
  </div>
</div>

<Status {data}>
  {#snippet children(review)}
    <article class="stack">
      <div class="row spread">
        <div>
          <h2>{review.title}</h2>
          {#if kind === "weekly"}<p class="muted">{shortDate(review.start)} to {shortDate(review.end)}</p>{/if}
        </div>
        <div class="row">
          {#if review.exists}
            <button onclick={() => run(() => api.open({ type: "review", kind, date }))}><Icon name="open" />Open in Obsidian</button>
          {/if}
          <button class="primary" disabled={review.empty} onclick={() => write(review.id, false)}>
            Save review to {where}
          </button>
        </div>
      </div>

      {#if edited === review.id}
        <div class="stack confirm" role="alert">
          <p>
            You edited the generated part of this review by hand. Saving replaces those edits. A copy of the current file
            is kept in the logME settings folder, under backups.
          </p>
          <div class="row">
            <button onclick={() => write(review.id, true)}>Replace my edits</button>
            <button onclick={() => (edited = undefined)}>Keep my version</button>
          </div>
        </div>
      {/if}

      {#if kind === "daily"}
        <div class="stack inputs">
          <AddItem {date} section="Blockers" label="Add a blocker" />
          <AddItem {date} section="Lessons Learned" label="Add a lesson learned" />
          <AddItem {date} section="Tomorrow's Focus" label="Add a priority for tomorrow" task />
        </div>
      {/if}

      {#if review.empty}
        <Empty icon="reviews">Nothing was recorded in this period, so there is nothing to review.</Empty>
      {:else}
        <div class="note">{@html render(review.markdown, 1)}</div>
      {/if}

      {#if kind !== "daily" && review.exists}
        <form
          class="stack inputs"
          onsubmit={(e) => {
            e.preventDefault();
            reflect();
          }}
        >
          <label>
            <span>Add to your reflection. This part of the note is never regenerated.</span>
            <textarea rows="3" bind:value={reflection}></textarea>
          </label>
          <div><button disabled={!reflection.trim()}>Add reflection</button></div>
        </form>
      {/if}
    </article>
  {/snippet}
</Status>

<style>
  article {
    max-width: 48rem;
    gap: 1.25rem;
  }
  .inputs {
    gap: 0.5rem;
  }
  .confirm {
    padding: 0.875rem 1rem;
    border: 1px solid var(--warn);
    border-radius: var(--radius-lg);
  }
</style>
