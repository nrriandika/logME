<script lang="ts" module>
  // Drawn for logME on a 16 pixel grid, so no icon package is needed.
  const PATHS = {
    today: "M2.5 3.5h11v10h-11zM2.5 6.75h11M5.5 2v3M10.5 2v3",
    logs: "M2.5 4h11M2.5 8h11M2.5 12h6.5",
    projects: "M2 3.5h4.25L8 5.5h6v7.5H2z",
    reviews: "M3 3.25h10V14H3zM6 2h4v2.5H6zM5.75 9.25l1.75 1.75 3-3.5",
    settings: "M2 5h5.5M12 5h2M2 11h2M8.5 11H14M7.75 5a2 2 0 1 0 4 0 2 2 0 1 0-4 0M4.25 11a2 2 0 1 0 4 0 2 2 0 1 0-4 0",
    sidebar: "M2 3h12v10H2zM6 3v10",
    edit: "M3 13l.7-3L10.5 3.2l2.3 2.3L6 12.3zM9 4.7L11.3 7",
    copy: "M5.5 5.5h8v8h-8zM10.5 5.5v-3h-8v8h3",
    delete: "M2.5 4.5h11M6 4.5v-2h4v2M4.25 4.5l.5 9h6.5l.5-9M7 7v4M9 7v4",
    close: "M4 4l8 8M12 4l-8 8",
    add: "M8 3.5v9M3.5 8h9",
    check: "M3 8.5l3.25 3.25L13 4.5",
    open: "M9 3h4v4M13 3L7.5 8.5M11 9.5V13H3V5h3.5",
    search: "M7 2.5a4.5 4.5 0 1 0 0 9 4.5 4.5 0 1 0 0-9M10.25 10.25l3.5 3.5",
    previous: "M10 3.5L5.5 8l4.5 4.5",
    next: "M6 3.5L10.5 8 6 12.5",
    alert: "M8 2.5l6 11H2zM8 6.5v3.25M8 11v1.25",
  };
  export type IconName = keyof typeof PATHS;
</script>

<script lang="ts">
  let { name }: { name: IconName } = $props();
</script>

<svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true"><path d={PATHS[name]} /></svg>

<style>
  svg {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.3;
  }
</style>
