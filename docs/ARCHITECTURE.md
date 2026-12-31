# logME architecture

logME is a small Windows tray application that writes a work journal into an
existing Obsidian vault. Markdown files are the only store of user content.

## Shape

```text
 capture window ─┐  invoke   ┌─ src-tauri ──────────┐      ┌─ crates/core ─────────────┐
 (Svelte)        ├──────────▶│ commands, windows,   │─────▶│ parsing, safe writes,     │──▶ <vault>/logME/*.md
 main window    ─┘◀──────────│ tray, hotkey, watcher│      │ tasks, reviews, projects  │
 (Svelte)          events    └──────────────────────┘      └───────────────────────────┘
```

| Part | Responsibility | Depends on |
| --- | --- | --- |
| `crates/core` | Every rule about files and Markdown. No Tauri, no clock: callers pass in the time. | `chrono`, `serde`, `tempfile` |
| `src-tauri` | Native shell: windows, tray, global shortcut, startup entry, file watcher, settings. | core, Tauri v2 |
| `src` | Svelte UI. It never touches the filesystem; it only calls commands. | `@tauri-apps/api` |

Keeping the rules in a crate without Tauri means the tests that matter compile and run in seconds.

## Decisions

**No SQLite.** A day is a file of a few kilobytes and every screen reads a bounded
number of them (a week, a month, or the lookback window). Only log search reads all
days. An index would add a second copy of the truth that could drift from Obsidian.

**Line-based editing, not parse and re-serialise.** A Markdown round trip reformats
text the user wrote. logME finds the insertion point and splices lines, so every other
byte (line endings and BOM included) stays as it was.

**Safe writes.** Each change is read → transform → write a temp file in the same folder →
flush → lock the target against writers → confirm it still has the content that was read →
rename over it. If the content changed, the transform runs again on the new content. This
is what protects an edit made in Obsidian at the same moment.

**Semantic operations only.** The UI sends "append this entry" or "toggle this task",
never a whole file. A task toggle names the exact line it saw; if that line is gone, the
operation is refused and the view reloads. Editing or deleting an entry works the same way, with
a checksum of the whole entry. An edit rewrites only the parts that differ (text, properties,
category), so whatever was written by hand in the others stays.

**Generated blocks.** Reviews live between `<!-- logme:begin … -->` and
`<!-- logme:end … -->`. Regenerating replaces only that block. The begin marker carries a
checksum, so hand edits inside the block are detected and not replaced without confirmation.

**Carryover moves tasks.** The open task is copied to today first, then the original becomes
`- [>]`. If the process dies in between, the next run sees the task already exists today and
only finishes the marking. A carried task the user deletes does not come back.

**Two windows, different lifetimes.** The capture window stays loaded but hidden so the
shortcut feels instant. Closing the main window destroys it, returning its memory.

**The old name still works.** The application used to be called WorkOS. An existing `WorkOS`
folder is used in place and never renamed, `workos:` markers are read like `logme:` ones, and the
old settings are copied on the first start.

**One set of design tokens.** `src/app.css` defines every color, text size, spacing step and
duration, and components use only those. A theme changes the colors, and a density changes the
few sizes that depend on it through `data-density` on the root element. Quick capture has a fixed
window size and always uses the default density.

**Category colors belong to a place in the list.** The first eight categories in Settings get the
eight colors that people with color blindness can also tell apart, and any others a neutral one.
Nothing about colors is stored. The name is always next to the color.

## Text conventions

| Meaning | Written as |
| --- | --- |
| Entry | `### 09:15 — Category`, then optional `Project: [[Name]]` and `Tags: #a #b` lines |
| Task | `- [ ] Text [[Project]] #p1` (`#p1` high, `#p2` medium, `#p3` low) |
| Task states | `[ ]` open, `[x]` done, `[>]` carried to a later day, `[-]` cancelled |
| Accomplishment | tag `#win` |
| Technical improvement | tag `#improvement`, or a before/after measurement in the text |
| Business impact | tag `#impact` |

Reviews quote what was recorded and link to the day. A section with no data says so.

## Later phase: AI summaries

Not implemented. The seam is `reviews::build`, which returns structured data before anything
is rendered. A summariser would take that data and write a separate block, leaving the
deterministic one intact.
