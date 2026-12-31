import { beforeEach, expect, test, vi } from "vitest";
import type { Entry } from "./api";

vi.mock("./api", () => ({ api: {}, errorText: String }));
const { app, categoryColor } = await import("./app.svelte");
const { editedIn, editing, startEditing, stopEditing } = await import("./editing.svelte");

const entry = (line: number, key: string, body = key) => ({ date: "2027-01-04", line, key, body, listedTags: [] }) as unknown as Entry;

beforeEach(() => {
  stopEditing();
  app.notice = undefined;
});

test("the edited entry is found again after it moved, unless two could be meant", () => {
  startEditing(entry(5, "a"));
  expect(editedIn([entry(5, "a"), entry(9, "a")])?.line).toBe(5);
  expect(editedIn([entry(7, "a"), entry(5, "b")])?.line).toBe(7);
  expect(editedIn([entry(7, "a"), entry(9, "a")])).toBeUndefined();
  expect(editedIn([entry(5, "changed")])).toBeUndefined();
});

test("another entry does not replace unsaved changes", () => {
  startEditing(entry(1, "a"));
  startEditing(entry(2, "b"));
  expect(editing.entry?.key).toBe("b");
  editing.fields.text = "typed";
  startEditing(entry(1, "a"));
  expect([editing.entry?.key, editing.fields.text, app.notice?.error]).toEqual(["b", "typed", true]);
});

test("a category keeps its color through a rename, and the ninth is neutral", () => {
  const categories = Array.from({ length: 9 }, (_, i) => ({ name: `C${i}`, archived: false, former: i === 1 ? ["Old"] : [] }));
  app.ui = { settings: { categories } } as never;
  expect(["c0", "C1", "old", "C8", "Unknown"].map(categoryColor)).toEqual([
    "var(--cat-1)",
    "var(--cat-2)",
    "var(--cat-2)",
    "var(--cat-none)",
    "var(--cat-none)",
  ]);
});
