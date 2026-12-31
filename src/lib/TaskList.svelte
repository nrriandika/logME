<script lang="ts">
  import { api, type Task } from "./api";
  import { run } from "./app.svelte";
  import { shortDate } from "./dates";
  import { inline } from "./markdown";

  let { tasks, dated = false }: { tasks: Task[]; dated?: boolean } = $props();
  const PRIORITY = ["", "high", "medium", "low"];
</script>

<ul class="plain">
  {#each tasks as task (`${task.date}:${task.line}:${task.raw}`)}
    <li>
      <label>
        <input
          type="checkbox"
          checked={task.status === "done"}
          onchange={(e) => {
            const done = e.currentTarget.checked;
            run(() => api.setTaskDone(task, done));
          }}
        />
        <span class={["text note", { done: task.status === "done" }]}>{@html inline(task.text)}</span>
      </label>
      {#if task.priority}<span class={task.priority === 1 ? "warn" : "muted"}>{PRIORITY[task.priority]}</span>{/if}
      {#if task.project}<span class="muted">{task.project}</span>{/if}
      {#if dated}<a class="mono" href="#logs/{task.date}">{shortDate(task.date)}</a>{/if}
    </li>
  {/each}
</ul>

<style>
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0 0.75rem;
    font-size: 0.857rem;
  }
  label {
    display: flex;
    flex: 1 1 12rem;
    align-items: baseline;
    gap: 0.625rem;
    padding: 0.25rem 0;
    cursor: pointer;
  }
  input {
    flex: none;
    transform: translateY(2px);
  }
  .text {
    font-size: 1rem;
    color: var(--ink);
  }
  .done {
    text-decoration: line-through;
    color: var(--muted);
  }
</style>
