<script lang="ts">
  import { api, errorText, type CaptureOptions, type Saved } from "./api";
  import { emptyFields, toNewEntry } from "./entry";
  import EntryFields from "./EntryFields.svelte";

  interface Props {
    /** Where the unsaved text is kept, so that closing the window does not lose it. */
    draft: string;
    rows?: number;
    shape: "box" | "fill";
    /** Reload the lists when this changes. */
    version?: number;
    onsaved: (saved: Saved) => void;
  }
  let { draft, rows = 3, shape, version = 0, onsaved }: Props = $props();

  // svelte-ignore state_referenced_locally
  let fields = $state({ ...emptyFields(), text: localStorage.getItem(draft) ?? "" });
  let options = $state<CaptureOptions>();
  let error = $state("");
  let saving = $state(false);
  let form: EntryFields;

  let last: string | undefined;
  export async function reload() {
    try {
      options = await api.captureOptions();
      // Follow the last choices, but only when they are news: what the user picked here
      // stays through a reload. Never touch a form with text in it.
      const now = JSON.stringify([options.lastProject, options.lastCategory]);
      if (last === undefined || (now !== last && !fields.text)) {
        fields.project = options.lastProject ?? "";
        fields.category = options.lastCategory ?? "";
      }
      last = now;
      error = "";
    } catch (e) {
      error = errorText(e);
    }
  }

  export function focus() {
    form.focus();
  }

  $effect(() => {
    void version;
    reload();
  });
  $effect(() => localStorage.setItem(draft, fields.text));

  async function save() {
    if (saving || !fields.text.trim()) return focus();
    saving = true;
    try {
      const saved = await api.capture(toNewEntry(fields));
      // Project and category stay for the next entry.
      fields.text = fields.typed = error = "";
      fields.tags = [];
      localStorage.setItem(draft, "");
      onsaved(saved);
    } catch (e) {
      error = `Not saved. ${errorText(e)}`;
    } finally {
      saving = false;
    }
  }
</script>

<EntryFields bind:this={form} bind:fields {options} label="What did you do?" {rows} {shape} onsave={save}>
  {#snippet actions()}
    {#if shape === "box"}<kbd>Ctrl+Enter</kbd>{/if}
    <button class="primary" disabled={saving || !fields.text.trim()} title="Ctrl+Enter">Save entry</button>
  {/snippet}
</EntryFields>
{#if error}<p class="error" role="alert">{error}</p>{/if}
