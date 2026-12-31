<script lang="ts">
  import type { CaptureOptions } from "./api";
  import { isNewProject, MARKS, type Fields } from "./entry";
  import Icon from "./Icon.svelte";
  import type { Snippet } from "svelte";
  import TagInput from "./TagInput.svelte";

  interface Props {
    fields: Fields;
    options: CaptureOptions | undefined;
    label: string;
    rows: number;
    onsave: () => void;
    /** `box`: the form is one frame around the text. `fill`: the text takes the space there is. */
    shape?: "box" | "fill" | "plain";
    /** Buttons at the end of the last row. */
    actions: Snippet;
  }
  let { fields = $bindable(), options, label, rows, onsave, shape = "plain", actions }: Props = $props();

  let area: HTMLTextAreaElement;
  const id = $props.id();
  // An old entry can have a category that is archived or was renamed since.
  const categories = $derived([
    ...new Set([...(options?.categories ?? []), ...(fields.category ? [fields.category] : [])]),
  ]);

  export function focus() {
    area.focus();
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      onsave();
    }
  }
  const toggle = (tag: string) =>
    (fields.tags = fields.tags.includes(tag) ? fields.tags.filter((t) => t !== tag) : [...fields.tags, tag]);
</script>

<!-- Ctrl+Enter saves from any field in the form. -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<form
  class={shape}
  {onkeydown}
  onsubmit={(e) => {
    e.preventDefault();
    onsave();
  }}
>
  <label class="text">
    <span>{label}</span>
    <textarea bind:this={area} bind:value={fields.text} style:--rows={rows} spellcheck="false"></textarea>
  </label>
  <div class="fields">
    <label>
      <span>Project{isNewProject(fields.project, options) ? " (new)" : ""}</span>
      <input bind:value={fields.project} list="{id}-projects" autocomplete="off" />
    </label>
    <datalist id="{id}-projects">
      {#each options?.projects ?? [] as name (name)}<option value={name}></option>{/each}
    </datalist>
    <label>
      <span>Category</span>
      <select bind:value={fields.category}>
        <option value="">None</option>
        {#each categories as name (name)}<option>{name}</option>{/each}
      </select>
    </label>
    <div>
      <label class="label" for="{id}-tags">Tags</label>
      <TagInput id="{id}-tags" bind:tags={fields.tags} bind:typed={fields.typed} />
    </div>
  </div>
  <div class="row spread">
    <div class="row marks" role="group" aria-label="Mark for reviews">
      {#each MARKS as { tag, hint } (tag)}
        <button type="button" class="quiet" title={hint} aria-pressed={fields.tags.includes(tag)} onclick={() => toggle(tag)}>
          <Icon name={fields.tags.includes(tag) ? "check" : "add"} />#{tag}
        </button>
      {/each}
    </div>
    <div class="row">{@render actions()}</div>
  </div>
</form>

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: 0.625rem;
  }
  textarea {
    /* Grows with the text, up to a point. */
    field-sizing: content;
    min-height: calc(var(--rows) * 1lh + 0.625rem);
    max-height: 45vh;
    padding: 0.25rem 0.5rem 0.375rem;
    font-size: var(--text-lg);
    resize: none;
  }
  .fields {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(9.5rem, 1fr));
    gap: 0.625rem;
  }
  .marks {
    gap: 0.25rem;
  }
  .marks button {
    padding: 0 0.5rem 0 0.25rem;
    font-size: var(--text-sm);
  }
  .marks button :global(svg) {
    width: 12px;
    height: 12px;
  }
  .marks button[aria-pressed="true"] {
    background: var(--selected);
    color: var(--ink);
    font-weight: 600;
  }

  .fill {
    flex: 1;
    min-height: 0;
  }
  .fill .text {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 3.5rem;
  }
  .fill textarea {
    flex: 1;
    field-sizing: fixed;
    min-height: 0;
    max-height: none;
  }

  .box {
    padding: 0.75rem 1rem 0.875rem;
    border: 1px solid var(--field);
    border-radius: var(--radius-lg);
    background: var(--surface);
    transition:
      border-color var(--fast),
      box-shadow var(--fast);
  }
  .box:has(textarea:focus) {
    border-color: var(--accent);
    box-shadow: 0 0 0 1px var(--accent);
  }
  .box textarea {
    margin: 0 -1rem;
    width: calc(100% + 2rem);
    padding: 0.125rem 1rem 0.5rem;
    border-width: 0 0 1px;
    border-color: var(--line) !important;
    border-radius: 0;
    background: none;
    /* The frame around it shows the focus. Windows contrast themes show this outline. */
    outline-color: transparent;
  }
</style>
