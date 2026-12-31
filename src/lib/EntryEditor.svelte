<script lang="ts">
  import { onMount } from "svelte";
  import { api, type CaptureOptions, type Entry } from "./api";
  import { run } from "./app.svelte";
  import { editing, stopEditing } from "./editing.svelte";
  import { toNewEntry } from "./entry";
  import EntryFields from "./EntryFields.svelte";

  let { entry, onclose }: { entry: Entry; onclose?: () => void } = $props();

  let options = $state<CaptureOptions>();
  let saving = $state(false);
  let form: EntryFields;
  let box: HTMLElement;

  onMount(() => {
    form.focus();
    box.scrollIntoView({ block: "nearest" });
    // Without the lists the fields still work, only without suggestions.
    api.captureOptions().then(
      (o) => (options = o),
      () => {},
    );
  });

  function close() {
    stopEditing();
    onclose?.();
  }
  async function save() {
    if (saving || !editing.fields.text.trim()) return form.focus();
    saving = true;
    const saved = await run(
      () => api.updateEntry(entry, toNewEntry(editing.fields)),
      () => "Entry updated.",
    );
    saving = false;
    if (saved) close();
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  bind:this={box}
  onkeydown={(e) => {
    if (e.key === "Escape") close();
  }}
>
  <EntryFields bind:this={form} bind:fields={editing.fields} {options} label="Edit entry" rows={2} onsave={save}>
    {#snippet actions()}
      <button type="button" onclick={close}>Cancel</button>
      <button class="primary" disabled={saving || !editing.fields.text.trim()} title="Ctrl+Enter">Save changes</button>
    {/snippet}
  </EntryFields>
</div>

<style>
  div {
    /* Room below the buttons when it is scrolled into view. */
    scroll-margin: 1rem;
  }
</style>
