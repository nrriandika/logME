<script lang="ts" generics="T">
  import type { Snippet } from "svelte";
  import { refresh, type Resource } from "./app.svelte";
  import Icon from "./Icon.svelte";

  let { data, children }: { data: Resource<T>; children: Snippet<[T]> } = $props();
</script>

{#if data.error}
  <div class="row" role="alert">
    <Icon name="alert" />
    <p class="error">{data.error}</p>
    <button onclick={refresh}>Try again</button>
  </div>
{/if}
{#if data.value !== undefined}
  {@render children(data.value)}
{:else if !data.error}
  <p class="muted" role="status">Loading</p>
{/if}
