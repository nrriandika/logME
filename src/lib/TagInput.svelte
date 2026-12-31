<script lang="ts">
  import { addTags } from "./entry";
  import Icon from "./Icon.svelte";

  let { id, tags = $bindable(), typed = $bindable() }: { id: string; tags: string[]; typed: string } = $props();
  let input: HTMLInputElement;

  /** A space or comma ends a tag. */
  function oninput() {
    const end = Math.max(typed.lastIndexOf(" "), typed.lastIndexOf(","));
    if (end < 0) return;
    tags = addTags(tags, typed.slice(0, end));
    typed = typed.slice(end + 1);
  }
  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Backspace" && !typed && tags.length) tags = tags.slice(0, -1);
  }
</script>

<!-- Clicking beside the tags is a shortcut to the input, which is reachable without it. -->
<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
<div class="field" onclick={(e) => e.target === e.currentTarget && input.focus()}>
  {#each tags as tag (tag)}
    <span class="chip">
      #{tag}
      <button
        type="button"
        aria-label="Remove tag {tag}"
        title="Remove"
        onclick={() => {
          tags = tags.filter((t) => t !== tag);
          input.focus();
        }}><Icon name="close" /></button
      >
    </span>
  {/each}
  <input {id} bind:this={input} bind:value={typed} {oninput} {onkeydown} autocomplete="off" spellcheck="false" />
</div>

<style>
  .field {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.25rem;
    padding: 2px 4px;
    cursor: text;
  }
  .field:focus-within:has(input:focus) {
    border-color: var(--accent);
    box-shadow: 0 0 0 1px var(--accent);
  }
  .field input {
    flex: 1 1 4rem;
    width: 4rem;
    min-height: calc(var(--control) - 8px);
    padding: 0 0.25rem;
    border: 0;
    background: none;
    /* The frame around it shows the focus. Windows contrast themes show this outline. */
    outline-color: transparent;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    max-width: 100%;
    padding-left: 0.375rem;
    border-radius: var(--radius);
    background: var(--selected);
    font-size: var(--text-sm);
    overflow-wrap: anywhere;
  }
  .chip button {
    width: 20px;
    min-height: 22px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--muted);
  }
  .chip button:hover {
    background: var(--press);
    color: var(--ink);
  }
  .chip :global(svg) {
    width: 11px;
    height: 11px;
  }
</style>
