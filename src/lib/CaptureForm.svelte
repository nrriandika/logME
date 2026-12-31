<script lang="ts">
  import { api, errorText, type CaptureOptions, type Saved } from "./api";

  interface Props {
    /** Where the unsaved text is kept, so that closing the window does not lose it. */
    draft: string;
    rows?: number;
    /** Reload the lists when this changes. */
    version?: number;
    onsaved: (saved: Saved) => void;
  }
  let { draft, rows = 3, version = 0, onsaved }: Props = $props();

  const MARKS = [
    { tag: "win", hint: "Listed under key accomplishments" },
    { tag: "improvement", hint: "Listed under technical improvements" },
    { tag: "impact", hint: "Listed under business impact" },
  ];

  // svelte-ignore state_referenced_locally
  let text = $state(localStorage.getItem(draft) ?? "");
  let project = $state("");
  let category = $state("");
  let tags = $state("");
  let marks = $state<string[]>([]);
  let options = $state<CaptureOptions>();
  let error = $state("");
  let saving = $state(false);
  let area: HTMLTextAreaElement;
  const id = $props.id();

  const isNew = $derived(
    !!project.trim() && !!options && !options.projects.some((p) => p.toLowerCase() === project.trim().toLowerCase()),
  );

  let filled = false;
  export async function reload() {
    try {
      options = await api.captureOptions();
      // Only fill in the last choices while the form is untouched.
      if (!filled || !text) {
        project = options.lastProject ?? "";
        category = options.lastCategory ?? "";
        filled = true;
      }
      error = "";
    } catch (e) {
      error = errorText(e);
    }
  }

  export function focus() {
    area.focus();
  }

  $effect(() => {
    void version;
    reload();
  });
  $effect(() => localStorage.setItem(draft, text));

  async function save() {
    if (saving || !text.trim()) return area.focus();
    saving = true;
    try {
      const saved = await api.capture({
        text,
        project: project.trim() || null,
        category: category || null,
        tags: [...marks, ...tags.split(/[\s,]+/).filter(Boolean)],
      });
      text = tags = error = "";
      marks = [];
      localStorage.setItem(draft, "");
      onsaved(saved);
    } catch (e) {
      error = `Not saved. ${errorText(e)}`;
    } finally {
      saving = false;
    }
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      save();
    }
  }
</script>

<!-- Ctrl+Enter saves from any field in the form. -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<form
  {onkeydown}
  onsubmit={(e) => {
    e.preventDefault();
    save();
  }}
>
  <label class="text">
    <span>What did you do?</span>
    <textarea bind:this={area} bind:value={text} {rows} spellcheck="false"></textarea>
  </label>
  <div class="fields">
    <label>
      <span>Project{isNew ? " (new)" : ""}</span>
      <input bind:value={project} list="{id}-projects" autocomplete="off" />
    </label>
    <datalist id="{id}-projects">
      {#each options?.projects ?? [] as name (name)}<option value={name}></option>{/each}
    </datalist>
    <label>
      <span>Category</span>
      <select bind:value={category}>
        <option value="">None</option>
        {#each options?.categories ?? [] as name (name)}<option>{name}</option>{/each}
      </select>
    </label>
    <label>
      <span>Tags</span>
      <input bind:value={tags} autocomplete="off" />
    </label>
  </div>
  <div class="row spread">
    <div class="row marks" role="group" aria-label="Mark for reviews">
      {#each MARKS as { tag, hint } (tag)}
        <button
          type="button"
          title={hint}
          aria-pressed={marks.includes(tag)}
          onclick={() => (marks = marks.includes(tag) ? marks.filter((m) => m !== tag) : [...marks, tag])}
        >
          #{tag}
        </button>
      {/each}
    </div>
    <button class="primary" disabled={saving || !text.trim()} title="Ctrl+Enter">Save entry</button>
  </div>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</form>

<style>
  form {
    display: grid;
    gap: 0.625rem;
  }
  .fields {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(9.5rem, 1fr));
    gap: 0.625rem;
  }
  .marks {
    gap: 0.375rem;
  }
  .marks button {
    min-height: 28px;
    padding: 0 0.5rem;
    font-size: 0.857rem;
  }
</style>
