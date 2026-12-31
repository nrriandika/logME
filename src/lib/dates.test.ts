import { expect, test } from "vitest";
import { addDays, isDate, longDate, step } from "./dates";

test("steps across year, month and leap day boundaries", () => {
  expect(addDays("2026-12-31", 1)).toBe("2027-01-01");
  expect(step("weekly", "2027-01-04", -1)).toBe("2026-12-28");
  expect(step("monthly", "2027-01-31", 1)).toBe("2027-02-01");
  expect(step("monthly", "2027-01-31", -1)).toBe("2026-12-01");
  expect(step("daily", "2028-02-28", 1)).toBe("2028-02-29");
});

test("formatting and validation", () => {
  expect(longDate("2027-01-04")).toBe("Monday, 4 January 2027");
  expect(isDate("2027-01-04")).toBe(true);
  expect(isDate("2027-13-04")).toBe(false);
  expect(isDate("x")).toBe(false);
});
