<script lang="ts">
  import type { Entry } from "./api";
  import { shortDate } from "./dates";
  import { render } from "./markdown";

  let { entries, dated = false }: { entries: Entry[]; dated?: boolean } = $props();
</script>

<ul class="plain">
  {#each entries as entry, i (i)}
    {#if dated && entry.date !== entries[i - 1]?.date}
      <li class="day"><a href="#logs/{entry.date}">{shortDate(entry.date)}</a></li>
    {/if}
    <li class="entry">
      <span class="mono muted">{entry.time}</span>
      <div>
        {#if entry.category || entry.project}
          <p class="meta">
            {#if entry.project}<strong>{entry.project}</strong>{/if}
            {#if entry.category}<span class="muted">{entry.category}</span>{/if}
          </p>
        {/if}
        <div class="note">{@html render(entry.body, 2)}</div>
      </div>
    </li>
  {/each}
</ul>

<style>
  .entry {
    display: grid;
    grid-template-columns: var(--gutter) minmax(0, 1fr);
    padding: 0.5rem 0;
    border-top: 1px solid var(--line);
  }
  .entry .mono {
    line-height: 1.75;
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    gap: 0 0.625rem;
  }
  .meta strong {
    font-weight: 600;
  }
  .day {
    padding: 0.75rem 0 0.25rem;
  }
  .day:first-child {
    padding-top: 0;
  }
</style>
