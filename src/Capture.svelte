<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import { api, type Saved } from "./lib/api";
  import CaptureForm from "./lib/CaptureForm.svelte";

  let form: CaptureForm;
  let warning = $state("");
  let version = $state(0);

  onMount(() => {
    const shown = listen("capture-shown", () => {
      warning = "";
      version++;
      form.focus();
    });
    return () => void shown.then((stop) => stop());
  });

  function onsaved(saved: Saved) {
    api.mark("capture-saved");
    if (saved.inboxReason) {
      warning = `Saved to the Inbox folder instead of today's log. ${saved.inboxReason}`;
      form.focus();
    } else {
      api.hideCapture();
    }
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && !e.defaultPrevented && api.hideCapture()} />

<main>
  <header data-tauri-drag-region>
    <h1 data-tauri-drag-region>Quick capture</h1>
    <span class="muted" data-tauri-drag-region>Ctrl+Enter saves, Esc closes and keeps the text</span>
  </header>
  <CaptureForm bind:this={form} draft="capture-draft" rows={5} {version} {onsaved} />
  {#if warning}<p class="warn" role="alert">{warning}</p>{/if}
</main>

<style>
  main {
    height: 100vh;
    padding: 0.625rem 1rem 1rem;
    border: 1px solid var(--field);
    overflow: auto;
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    margin-bottom: 0.25rem;
    cursor: default;
    user-select: none;
  }
  h1 {
    font-size: 1rem;
  }
  header span {
    font-size: 0.857rem;
  }
</style>
