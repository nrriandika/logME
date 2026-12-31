import type { Entry } from "./api";
import { notify } from "./app.svelte";
import { emptyFields, toFields } from "./entry";

/** The entry that is being edited. Kept here, not in the list, so that neither a reload nor
    a look at another screen loses what was typed. */
export const editing = $state({ entry: undefined as Entry | undefined, fields: emptyFields(), before: "" });

export function startEditing(entry: Entry) {
  if (editing.entry && JSON.stringify(editing.fields) !== editing.before) {
    return notify("Save or cancel the entry you are editing first.", true);
  }
  editing.entry = entry;
  editing.fields = toFields(entry);
  editing.before = JSON.stringify(editing.fields);
}

export function stopEditing() {
  editing.entry = undefined;
}

/** The entry being edited as it is in this list now. Its line can have moved. */
export function editedIn(entries: Entry[]): Entry | undefined {
  const old = editing.entry;
  if (!old) return undefined;
  const same = entries.filter((e) => e.date === old.date && e.key === old.key);
  return same.find((e) => e.line === old.line) ?? (same.length === 1 ? same[0] : undefined);
}
