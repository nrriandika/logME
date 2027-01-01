<script module lang="ts">
  /** Saves run one after another, so a quick second click cannot be overtaken by the first. */
  let queue: Promise<unknown> = Promise.resolve();
</script>

<script lang="ts">
  import { tick, untrack } from "svelte";
  import { SvelteMap } from "svelte/reactivity";
  import { api, type Task } from "./api";
  import { run } from "./app.svelte";
  import { shortDate } from "./dates";
  import { inline } from "./markdown";

  let { tasks, dated = false }: { tasks: Task[]; dated?: boolean } = $props();
  const PRIORITY = ["", "High", "Medium", "Low"];

  /** What was clicked last. Shown until a list loaded after the save arrives, because a list
      that was already on its way still has the old state. */
  const clicked = new SvelteMap<string, { done: boolean; saved: boolean }>();
  const id = (task: Task) => `${task.date}:${task.line}:${task.text}`;
  const isDone = (task: Task) => clicked.get(id(task))?.done ?? task.status === "done";

  $effect.pre(() => {
    void tasks;
    untrack(() => {
      for (const [key, click] of clicked) if (click.saved) clicked.delete(key);
    });
  });

  async function toggle(task: Task, done: boolean) {
    const key = id(task);
    const click = { done, saved: false };
    const isLast = () => clicked.get(key) === click;
    clicked.set(key, click);
    const ok = await run(
      () => {
        const save = queue.then(() => api.setTaskDone(task, done));
        queue = save.catch(() => {});
        return save;
      },
      () => (done && isLast() ? "Task completed." : undefined),
    );
    // From here on, only a list loaded after the save can arrive.
    await tick();
    if (ok) click.saved = true;
    else if (isLast()) clicked.delete(key);
  }
</script>

<ul class="plain">
  <!-- By line, not by content: ticking a task changes its line, and the checkbox must keep the focus. -->
  {#each tasks as task (`${task.date}:${task.line}`)}
    <li>
      <label>
        <input type="checkbox" checked={isDone(task)} onchange={(e) => toggle(task, e.currentTarget.checked)} />
        <span class={["text note", { done: isDone(task) }]}>{@html inline(task.text)}</span>
      </label>
      <span class="meta">
        {#if task.project}<span class="muted">{task.project}</span>{/if}
        <span class={["priority", { high: task.priority === 1 }]}>
          {#if task.priority}
            <svg viewBox="0 0 12 12" width="12" height="12" aria-hidden="true">
              {#each [1, 2, 3] as bar (bar)}
                <rect class={{ off: bar > 4 - task.priority }} x={bar * 4 - 4} y={9 - bar * 3} width="3" height={3 + bar * 3} />
              {/each}
            </svg>
            {PRIORITY[task.priority]}
          {/if}
        </span>
        {#if dated}<a class="mono" href="#logs/{task.date}">{shortDate(task.date)}</a>{/if}
      </span>
    </li>
  {/each}
</ul>

<style>
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 0 0.875rem;
    margin: 0 -0.5rem;
    padding: 0 0.5rem;
    border-radius: var(--radius);
    font-size: var(--text-sm);
    transition: background-color var(--fast);
  }
  li:hover {
    background: var(--hover);
  }
  label {
    display: flex;
    flex: 1 1 12rem;
    gap: 0.625rem;
    padding: var(--row) 0;
    cursor: pointer;
  }
  input {
    /* In the middle of the first line of text. */
    margin-top: calc((var(--leading) * 1rem - 16px) / 2);
  }
  .meta {
    display: flex;
    align-items: baseline;
    gap: 0.875rem;
    padding: var(--row) 0;
    /* As high as the first line of the task, so that both are level. */
    line-height: calc(var(--leading) * 1rem);
  }
  .text {
    font-size: var(--text-md);
    color: var(--ink);
    text-decoration: line-through transparent;
    transition:
      color var(--fast),
      text-decoration-color var(--fast);
  }
  .done {
    color: var(--muted);
    text-decoration-color: currentColor;
  }
  .priority {
    /* Always there, so that the columns line up. */
    width: 4.25rem;
    color: var(--muted);
  }
  .high {
    color: var(--warn);
  }
  svg {
    margin-right: 0.25rem;
    fill: currentColor;
  }
  .off {
    opacity: 0.3;
  }
  a {
    color: var(--muted);
    text-decoration-color: var(--field);
  }
  a:hover {
    color: var(--ink);
  }
  @media (max-width: 640px) {
    .meta {
      flex-basis: 100%;
      /* Below the text, not below the checkbox. */
      padding: 0 0 var(--row) calc(16px + 0.625rem);
    }
    .priority {
      width: auto;
    }
  }
</style>
