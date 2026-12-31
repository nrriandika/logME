import type { Kind } from "./api";

// Dates travel as YYYY-MM-DD. Noon UTC keeps arithmetic clear of time zones and
// daylight saving changes.
const parse = (date: string) => new Date(`${date}T12:00:00Z`);
const format = (date: Date) => date.toISOString().slice(0, 10);
const show = (date: string, options: Intl.DateTimeFormatOptions) =>
  new Intl.DateTimeFormat("en-GB", { ...options, timeZone: "UTC" }).format(parse(date));

export const longDate = (date: string) =>
  show(date, { weekday: "long", day: "numeric", month: "long", year: "numeric" });
export const shortDate = (date: string) => show(date, { weekday: "short", day: "numeric", month: "short" });
export const weekday = (date: string) => show(date, { weekday: "short" });
export const monthYear = (date: string) => show(date, { month: "long", year: "numeric" });

export function addDays(date: string, days: number): string {
  const d = parse(date);
  d.setUTCDate(d.getUTCDate() + days);
  return format(d);
}

/** Move by one day, week or month. Months go to the first day so that none is skipped. */
export function step(kind: Kind, date: string, direction: 1 | -1): string {
  if (kind === "daily") return addDays(date, direction);
  if (kind === "weekly") return addDays(date, 7 * direction);
  const d = parse(date);
  d.setUTCDate(1);
  d.setUTCMonth(d.getUTCMonth() + direction);
  return format(d);
}

export const isDate = (text: string | undefined): text is string =>
  !!text && /^\d{4}-\d{2}-\d{2}$/.test(text) && !Number.isNaN(parse(text).getTime());
