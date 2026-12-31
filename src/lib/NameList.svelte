<script lang="ts" generics="T extends { name: string; archived: boolean }">
  import type { Snippet } from "svelte";
  import { run } from "./app.svelte";
  import Empty from "./Empty.svelte";
  import type { IconName } from "./Icon.svelte";

  interface Props {
    items: T[];
    /** Singular, for labels: "project" or "category". */
    kind: string;
    empty: string;
    icon: IconName;
    /** What stands before the name. */
    mark?: Snippet<[T]>;
    add: (name: string) => Promise<unknown>;
    rename: (from: string, to: string) => Promise<unknown>;
    archive: (name: string, archived: boolean) => Promise<unknown>;
    details?: Snippet<[T]>;
    open?: (name: string) => Promise<unknown>;
  }
  let { items, kind, empty, icon, mark, add, rename, archive, details, open }: Props = $props();

  let name = $state("");
  let editing = $state<string>();
  let renamed = $state("");
  const id = $props.id();
  const active = $derived(items.filter((i) => !i.archived));
  const archived = $derived(items.filter((i) => i.archived));

  async function saveName(from: string) {
    if (renamed.trim() === from || (await run(() => rename(from, renamed)))) editing = undefined;
  }
</script>

<form
  class="row"
  onsubmit={async (e) => {
    e.preventDefault();
    if (await run(() => add(name))) name = "";
  }}
>
  <div class="grow">
    <label class="sr" for="{id}-new">New {kind}</label>
    <input id="{id}-new" bind:value={name} placeholder="New {kind}" autocomplete="off" />
  </div>
  <button disabled={!name.trim()}>Add {kind}</button>
</form>

{#if active.length}
  <ul class="plain">
    {#each active as item (item.name)}
      <li>
        {#if editing === item.name}
          <form
            class="row grow"
            onsubmit={(e) => {
              e.preventDefault();
              saveName(item.name);
            }}
          >
            <div class="grow">
              <label class="sr" for="{id}-rename">New name for {item.name}</label>
              <input
                id="{id}-rename"
                {@attach (input) => input.select()}
                bind:value={renamed}
                autocomplete="off"
                onkeydown={(e) => e.key === "Escape" && (editing = undefined)}
              />
            </div>
            <button class="primary" disabled={!renamed.trim()}>Save name</button>
            <button type="button" onclick={() => (editing = undefined)}>Cancel</button>
          </form>
        {:else}
          {@render mark?.(item)}
          <div class="grow name">
            <span>{item.name}</span>
            {@render details?.(item)}
          </div>
          <div class="row actions">
            {#if open}
              <button class="quiet" aria-label="Open {item.name} in Obsidian" onclick={() => run(() => open(item.name))}>Open</button>
            {/if}
            <button
              class="quiet"
              aria-label="Rename {item.name}"
              onclick={() => {
                renamed = item.name;
                editing = item.name;
              }}>Rename</button
            >
            <button class="quiet" aria-label="Archive {item.name}" onclick={() => run(() => archive(item.name, true))}>Archive</button>
          </div>
        {/if}
      </li>
    {/each}
  </ul>
{:else}
  <Empty {icon}>{empty}</Empty>
{/if}

{#if archived.length}
  <details>
    <summary>Archived ({archived.length})</summary>
    <ul class="plain">
      {#each archived as item (item.name)}
        <li>
          <span class="grow muted">{item.name}</span>
          <button class="quiet" aria-label="Restore {item.name}" onclick={() => run(() => archive(item.name, false))}>Restore</button>
        </li>
      {/each}
    </ul>
  </details>
{/if}

<style>
  li {
    position: relative;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.25rem 0.5rem;
    min-height: calc(var(--control) + 0.5rem);
    margin: 0 -0.5rem;
    padding: var(--row) 0.5rem;
    border-radius: var(--radius);
    transition: background-color var(--fast);
  }
  li:hover {
    background: var(--hover);
  }
  li + li::before {
    position: absolute;
    inset: 0 0.5rem auto;
    border-top: 1px solid var(--line);
    content: "";
  }
  summary {
    width: fit-content;
    padding: 0.25rem 0;
    color: var(--muted);
  }
  .name {
    overflow-wrap: anywhere;
  }
  .actions {
    gap: 0;
  }
</style>
