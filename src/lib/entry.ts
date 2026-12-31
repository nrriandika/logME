import type { CaptureOptions, Entry, NewEntry } from "./api";

/** What the form for an entry holds while it is being filled in. */
export interface Fields {
  text: string;
  project: string;
  category: string;
  tags: string[];
  /** Typed in the tag field but not yet a tag of its own. */
  typed: string;
}

/** Tags that decide where an entry appears in reviews. */
export const MARKS = [
  { tag: "win", hint: "Listed under key accomplishments" },
  { tag: "improvement", hint: "Listed under technical improvements" },
  { tag: "impact", hint: "Listed under business impact" },
];

export const emptyFields = (): Fields => ({ text: "", project: "", category: "", tags: [], typed: "" });

/** The same rule as `clean_tag` in the core: up to the first character a tag cannot have. */
function cleanTag(raw: string): string | undefined {
  const tag = /^[\p{L}\p{N}_/-]+/u.exec(raw.trim().replace(/^#+/, ""))?.[0];
  return tag && /\D/.test(tag) ? tag.toLowerCase() : undefined;
}

/** `tags` with the ones in `text` added, each once. */
export function addTags(tags: string[], text: string): string[] {
  const more = text.split(/[\s,]+/).flatMap((t) => cleanTag(t) ?? []);
  return [...new Set([...tags, ...more])];
}

/** What gets saved. The tags for reviews come first, and unfinished typing counts. */
export function toNewEntry(fields: Fields): NewEntry {
  const tags = addTags(fields.tags, fields.typed);
  const marks = MARKS.map((m) => m.tag).filter((t) => tags.includes(t));
  return {
    text: fields.text,
    project: fields.project.trim() || null,
    category: fields.category || null,
    tags: [...marks, ...tags.filter((t) => !marks.includes(t))],
  };
}

export const toFields = (entry: Entry): Fields => ({
  text: entry.body,
  project: entry.project ?? "",
  category: entry.category ?? "",
  tags: [...entry.listedTags],
  typed: "",
});

export const isNewProject = (name: string, options: CaptureOptions | undefined) =>
  !!name.trim() && !!options && !options.projects.some((p) => p.toLowerCase() === name.trim().toLowerCase());
