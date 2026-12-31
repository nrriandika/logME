<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon, { type IconName } from "./Icon.svelte";

  let { icon, children }: { icon: IconName; children: Snippet } = $props();
</script>

<p class="muted"><Icon name={icon} /><span>{@render children()}</span></p>

<style>
  p {
    display: flex;
    gap: 0.625rem;
    padding: 0.25rem 0;
    overflow-wrap: anywhere;
  }
  p :global(svg) {
    margin-top: 0.15rem;
  }
  span {
    min-width: 0;
  }
</style>
