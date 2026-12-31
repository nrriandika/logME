<script lang="ts">
  import { api, type Section } from "./api";
  import { run } from "./app.svelte";
  import Icon from "./Icon.svelte";

  interface Props {
    date: string;
    section: Section;
    label: string;
    /** Add a checkbox with priority and project instead of a plain bullet. */
    task?: boolean;
    projects?: string[];
  }
  let { date, section, label, task = false, projects = [] }: Props = $props();

  let text = $state("");
  let priority = $state("");
  let project = $state("");
  const id = $props.id();

  async function add() {
    const item = { text, task, priority: priority ? Number(priority) : null, project: project || null };
    if (await run(() => api.addItem(date, section, item))) text = "";
  }
</script>

<form
  class="row"
  onsubmit={(e) => {
    e.preventDefault();
    add();
  }}
>
  <div class="grow">
    <label class="sr" for="{id}-text">{label}</label>
    <input id="{id}-text" bind:value={text} placeholder={label} autocomplete="off" />
  </div>
  {#if task}
    <div>
      <label class="sr" for="{id}-priority">Priority</label>
      <select id="{id}-priority" bind:value={priority}>
        <option value="">No priority</option>
        <option value="1">High</option>
        <option value="2">Medium</option>
        <option value="3">Low</option>
      </select>
    </div>
    {#if projects.length}
      <div class="project">
        <label class="sr" for="{id}-project">Project</label>
        <select id="{id}-project" bind:value={project}>
          <option value="">No project</option>
          {#each projects as name (name)}<option>{name}</option>{/each}
        </select>
      </div>
    {/if}
  {/if}
  <button disabled={!text.trim()}><Icon name="add" />Add</button>
</form>

<style>
  .grow {
    flex-basis: 7rem;
  }
  .project {
    max-width: 11rem;
  }
</style>
