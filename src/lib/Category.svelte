<script lang="ts">
  import { categoryColor } from "./app.svelte";

  let { name }: { name: string } = $props();
</script>

<span style:--color={categoryColor(name)}>{name}</span>

<style>
  span {
    display: inline-flex;
    align-items: center;
    gap: 0.375rem;
    padding: 0 0.4rem;
    border-radius: var(--radius);
    background: color-mix(in srgb, var(--color) 12%, transparent);
    font-size: var(--text-sm);
  }
  span::before {
    width: 7px;
    height: 7px;
    border-radius: 2px;
    background: var(--color);
    content: "";
  }
</style>
