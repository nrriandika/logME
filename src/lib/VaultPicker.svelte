<script lang="ts">
  import { api } from "./api";
  import { app, run } from "./app.svelte";

  let path = $state(app.ui?.settings.vault ?? "");

  async function browse() {
    const picked = await api.pickVault();
    if (picked) {
      path = picked;
      use();
    }
  }
  const use = () => run(() => api.setVault(path.trim()), () => "Vault connected.");
</script>

<form
  class="stack"
  onsubmit={(e) => {
    e.preventDefault();
    use();
  }}
>
  <label>
    <span>Obsidian vault folder</span>
    <input bind:value={path} autocomplete="off" spellcheck="false" />
  </label>
  <div class="row">
    <button type="button" onclick={browse}>Browse</button>
    <button class="primary" disabled={!path.trim() || path.trim() === app.ui?.settings.vault}>Use this folder</button>
  </div>
</form>
