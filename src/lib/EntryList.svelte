<script lang="ts">
  import { tick } from "svelte";
  import { api, type Entry } from "./api";
  import { notify, run } from "./app.svelte";
  import Category from "./Category.svelte";
  import { shortDate } from "./dates";
  import { editedIn, startEditing } from "./editing.svelte";
  import EntryEditor from "./EntryEditor.svelte";
  import Icon from "./Icon.svelte";
  import { render } from "./markdown";

  let { entries, dated = false }: { entries: Entry[]; dated?: boolean } = $props();

  const edited = $derived(editedIn(entries));
  const exact = (e: Entry) => `${e.date}:${e.line}:${e.key}`;
  /** The entry the user is asked about before it is deleted. */
  let deleting = $state<string>();

  async function focusOn(action: "edit" | "delete", entry: Entry | undefined) {
    await tick();
    if (entry) document.getElementById(`${action}-${entry.date}-${entry.line}`)?.focus();
  }
  async function copy(entry: Entry) {
    try {
      await navigator.clipboard.writeText(entry.body);
      notify("Copied.");
    } catch {
      notify("Could not copy the entry to the clipboard.", true);
    }
  }
  function keep(entry: Entry) {
    deleting = undefined;
    focusOn("delete", entry);
  }
  async function remove(entry: Entry, next: Entry | undefined) {
    if (await run(() => api.deleteEntry(entry), () => "Entry deleted.")) focusOn("edit", next);
    deleting = undefined;
  }
</script>

<ul class="plain">
  {#each entries as entry, i (`${entry.date}:${entry.line}`)}
    {#if dated && entry.date !== entries[i - 1]?.date}
      <li class="day"><a href="#logs/{entry.date}">{shortDate(entry.date)}</a></li>
    {/if}
    <li class="entry">
      <span class="mono muted">{entry.time}</span>
      {#if entry === edited}
        <EntryEditor {entry} onclose={() => focusOn("edit", entry)} />
      {:else}
        <div>
          {#if entry.category || entry.project || entry.listedTags.length}
            <p class="meta">
              {#if entry.project}<strong>{entry.project}</strong>{/if}
              {#if entry.category}<Category name={entry.category} />{/if}
              {#each entry.listedTags as tag (tag)}<span class="muted small">#{tag}</span>{/each}
            </p>
          {/if}
          <div class="note">{@html render(entry.body, 2)}</div>
          {#if deleting === exact(entry)}
            <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
            <div class="row confirm" role="group" aria-label="Delete entry" onkeydown={(e) => e.key === "Escape" && keep(entry)}>
              <span>Delete this entry from the daily log?</span>
              <button onclick={() => remove(entry, entries[i + 1])}>Delete</button>
              <button {@attach (button) => button.focus()} onclick={() => keep(entry)}>Keep</button>
            </div>
          {/if}
        </div>
        {#if deleting !== exact(entry)}
          <div class="actions">
            <button
              id="edit-{entry.date}-{entry.line}"
              class="quiet icon"
              title="Edit"
              aria-label="Edit entry from {entry.time}"
              onclick={() => startEditing(entry)}><Icon name="edit" /></button
            >
            <button class="quiet icon" title="Copy text" aria-label="Copy entry from {entry.time}" onclick={() => copy(entry)}
              ><Icon name="copy" /></button
            >
            <button
              id="delete-{entry.date}-{entry.line}"
              class="quiet icon"
              title="Delete"
              aria-label="Delete entry from {entry.time}"
              onclick={() => (deleting = exact(entry))}><Icon name="delete" /></button
            >
          </div>
        {/if}
      {/if}
    </li>
  {/each}
</ul>

<style>
  .entry {
    position: relative;
    display: grid;
    grid-template-columns: var(--gutter) minmax(0, 1fr);
    /* The highlight is wider than the text, which stays in line with the headings. */
    margin: 0 -0.5rem;
    padding: var(--entry) 0.5rem;
    border-radius: var(--radius);
    transition: background-color var(--fast);
  }
  .entry + .entry::before {
    position: absolute;
    inset: 0 0.5rem auto;
    border-top: 1px solid var(--line);
    content: "";
  }
  .entry:hover {
    background: var(--hover);
  }
  .entry > .mono {
    line-height: calc(var(--leading) * 1rem);
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0 0.5rem;
    margin-bottom: 0.125rem;
  }
  .meta strong {
    font-weight: 600;
  }
  .day {
    padding: 0.75rem 0 0.125rem;
    font-size: var(--text-sm);
  }
  .day:first-child {
    padding-top: 0;
  }
  .day a {
    color: var(--muted);
    font-weight: 600;
    text-decoration: none;
  }
  .day a:hover {
    color: var(--ink);
    text-decoration: underline;
  }
  .actions {
    position: absolute;
    top: 3px;
    right: 3px;
    display: flex;
    border-radius: var(--radius);
    background: var(--hover);
    opacity: 0;
    transition: opacity var(--fast);
  }
  .entry:hover .actions,
  .actions:focus-within {
    opacity: 1;
  }
  /* Without a mouse there is nothing to hover with. */
  @media (hover: none) {
    .actions {
      position: static;
      grid-column: 2;
      background: none;
      opacity: 1;
    }
  }
  .confirm {
    margin-top: 0.375rem;
  }
</style>
