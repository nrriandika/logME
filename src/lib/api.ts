import { invoke } from "@tauri-apps/api/core";

export type Kind = "daily" | "weekly" | "monthly";
export type Section = "Today's Priorities" | "Blockers" | "Lessons Learned" | "Tomorrow's Focus";

export interface Entry {
  date: string;
  time: string;
  category: string | null;
  project: string | null;
  /** All tags, also the ones inside the text. */
  tags: string[];
  /** Only the tags on the `Tags:` line. */
  listedTags: string[];
  body: string;
  line: number;
  key: string;
}

export interface Task {
  date: string;
  line: number;
  raw: string;
  text: string;
  status: "open" | "done" | "moved" | "cancelled";
  priority: number | null;
  project: string | null;
  forTomorrow: boolean;
}

export interface DayLog {
  date: string;
  exists: boolean;
  entries: Entry[];
  tasks: Task[];
}

export interface ProjectRow {
  name: string;
  archived: boolean;
  entries: number;
  openTasks: number;
  lastEntry: string | null;
}

export interface Dashboard {
  today: DayLog;
  recent: Entry[];
  unfinished: Task[];
  projects: ProjectRow[];
  week: [date: string, entries: number][];
  weekCategories: { name: string; count: number }[];
  /** How many projects have an entry this week. */
  weekProjects: number;
  unreadable: string[];
}

export interface Category {
  name: string;
  archived: boolean;
  former: string[];
}

export interface AppError {
  code: string;
  message: string;
}

export interface UiState {
  settings: {
    vault: string | null;
    shortcut: string;
    theme: "system" | "light" | "dark";
    density: "compact" | "default" | "comfortable";
    sidebarCollapsed: boolean;
    categories: Category[];
    autoCarryover: boolean;
    autoReviews: boolean;
  };
  today: string;
  autostart: boolean;
  vaultError: AppError | null;
  isObsidian: boolean;
  folder: string;
  shortcutError: string | null;
}

export interface CaptureOptions {
  projects: string[];
  categories: string[];
  lastProject: string | null;
  lastCategory: string | null;
}

export interface NewEntry {
  text: string;
  project: string | null;
  category: string | null;
  tags: string[];
}

export interface Saved {
  date: string;
  time: string;
  duplicate: boolean;
  inboxReason: string | null;
}

export interface NewItem {
  text: string;
  task: boolean;
  priority?: number | null;
  project?: string | null;
}

export interface LogPage {
  rows: { date: string; entries: number; matches: string[] }[];
  more: boolean;
}

export interface Preview {
  id: string;
  title: string;
  start: string;
  end: string;
  markdown: string;
  empty: boolean;
  exists: boolean;
}

export type Preferences = Partial<{
  theme: string;
  density: string;
  sidebarCollapsed: boolean;
  shortcut: string;
  autoCarryover: boolean;
  autoReviews: boolean;
  autostart: boolean;
}>;

export type Note = { type: "review"; kind: Kind; date: string } | { type: "project"; name: string };

export const api = {
  state: () => invoke<UiState>("get_state"),
  pickVault: () => invoke<string | null>("pick_vault"),
  setVault: (path: string) => invoke<void>("set_vault", { path }),
  captureOptions: () => invoke<CaptureOptions>("capture_options"),
  capture: (entry: NewEntry) => invoke<Saved>("capture", { entry }),
  updateEntry: ({ date, line, key }: Entry, entry: NewEntry) => invoke<void>("update_entry", { date, line, key, entry }),
  deleteEntry: ({ date, line, key }: Entry) => invoke<void>("delete_entry", { date, line, key }),
  dashboard: () => invoke<Dashboard>("dashboard"),
  addItem: (date: string, section: Section, item: NewItem) => invoke<void>("add_item", { date, section, item }),
  setTaskDone: (task: Task, done: boolean) =>
    invoke<void>("set_task_done", { date: task.date, line: task.line, raw: task.raw, done }),
  carryOver: () => invoke<number>("carry_over"),
  logs: (query: string, skip: number) => invoke<LogPage>("logs", { query, skip }),
  dayText: (date: string) => invoke<string | null>("day_text", { date }),
  createProject: (name: string) => invoke<string>("project_create", { name }),
  renameProject: (from: string, to: string) => invoke<number>("project_rename", { from, to }),
  archiveProject: (name: string, archived: boolean) => invoke<void>("project_archive", { name, archived }),
  addCategory: (name: string) => invoke<void>("category_add", { name }),
  renameCategory: (from: string, to: string) => invoke<void>("category_rename", { from, to }),
  archiveCategory: (name: string, archived: boolean) => invoke<void>("category_archive", { name, archived }),
  preview: (kind: Kind, date: string) => invoke<Preview>("review_preview", { kind, date }),
  writeReview: (kind: Kind, date: string, replaceEdits: boolean) =>
    invoke<"created" | "updated" | "unchanged" | "edited">("review_write", { kind, date, replaceEdits }),
  reflect: (kind: Kind, date: string, text: string) => invoke<void>("review_reflect", { kind, date, text }),
  open: (note: Note) => invoke<void>("open_note", { note }),
  savePreferences: (preferences: Preferences) => invoke<void>("save_preferences", { preferences }),
  hideCapture: () => invoke<void>("hide_capture"),
  mark: (event: string) => invoke<void>("mark", { event }),
};

export function errorText(error: unknown): string {
  if (error && typeof error === "object" && "message" in error) return String(error.message);
  return String(error);
}
