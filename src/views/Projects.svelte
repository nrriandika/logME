<script lang="ts">
  import { api, type ProjectRow } from "../lib/api";
  import { notify, Resource } from "../lib/app.svelte";
  import { shortDate } from "../lib/dates";
  import NameList from "../lib/NameList.svelte";
  import Status from "../lib/Status.svelte";

  const data = new Resource(async () => (await api.dashboard()).projects);

  async function rename(from: string, to: string) {
    const files = await api.renameProject(from, to);
    notify(
      `Renamed. Links updated in ${files} journal ${files === 1 ? "note" : "notes"}. Other notes in the vault were not changed.`,
    );
  }
</script>

<header><h1>Projects</h1></header>
<p class="muted">Each project is a note in the Projects folder. Counts cover the last 30 days.</p>
<Status {data}>
  {#snippet children(items)}
    <div class="stack">
      <NameList
        {items}
        kind="project"
        icon="projects"
        empty="No active projects. Add one here, or type a new name when you capture an entry."
        add={api.createProject}
        {rename}
        archive={api.archiveProject}
        open={(name) => api.open({ type: "project", name })}
      >
        {#snippet details(p: ProjectRow)}
          <span class="muted small">
            {p.entries} {p.entries === 1 ? "entry" : "entries"}, {p.openTasks} open{p.lastEntry ? `, last on ${shortDate(p.lastEntry)}` : ""}
          </span>
        {/snippet}
      </NameList>
    </div>
  {/snippet}
</Status>

<style>
  span {
    display: block;
  }
</style>
