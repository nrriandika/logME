import { beforeEach, expect, test, vi } from "vitest";

vi.mock("./api", () => ({
  api: { state: vi.fn(async () => ({})) },
  errorText: (e: Error) => e.message,
}));
const { app, run } = await import("./app.svelte");

beforeEach(() => (app.notice = undefined));

test("the action runs whether or not there is a message for success", async () => {
  const action = vi.fn(async () => 3);
  expect(await run(action)).toBe(true);
  expect(action).toHaveBeenCalledTimes(1);
  expect(await run(action, (n) => `Moved ${n}`)).toBe(true);
  expect(action).toHaveBeenCalledTimes(2);
  expect(app.notice).toEqual({ text: "Moved 3", error: false });
});

test("a failed action is reported and stays visible", async () => {
  const failed = await run(async () => Promise.reject(new Error("locked")));
  expect(failed).toBe(false);
  expect(app.notice).toEqual({ text: "locked", error: true });
});
