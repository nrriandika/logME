import { api, errorText, type UiState } from "./api";

export const app = $state({
  ui: undefined as UiState | undefined,
  /** Increases when files or settings change. Screens reload when it does. */
  version: 0,
  notice: undefined as { text: string; error: boolean } | undefined,
});

let timer: ReturnType<typeof setTimeout>;

export function notify(text: string, error = false) {
  clearTimeout(timer);
  app.notice = { text, error };
  // Errors stay until dismissed: they may need to be read twice.
  if (!error) timer = setTimeout(() => (app.notice = undefined), 4000);
}

export async function refresh() {
  try {
    app.ui = await api.state();
    app.version++;
  } catch (e) {
    notify(errorText(e), true);
  }
}

/** Run an action, report how it went and reload. Returns whether it worked. */
export async function run<T>(action: () => Promise<T>, done?: (result: T) => string | undefined): Promise<boolean> {
  let ok = true;
  try {
    // Not inside the call below: `done?.()` does not evaluate its argument without `done`.
    const result = await action();
    const text = done?.(result);
    if (text) notify(text);
    else if (app.notice?.error) app.notice = undefined;
  } catch (e) {
    ok = false;
    notify(errorText(e), true);
  }
  await refresh();
  return ok;
}

/** The color for marks beside a category's name. It belongs to the category's place in the
    settings, so it is the same everywhere and survives a rename. */
export function categoryColor(name: string): string {
  const same = (other: string) => other.toLowerCase() === name.toLowerCase();
  const list = app.ui?.settings.categories ?? [];
  let at = list.findIndex((c) => same(c.name));
  if (at < 0) at = list.findIndex((c) => c.former.some(same));
  // There are eight colors that can be told apart. Any more categories share a neutral one.
  return at >= 0 && at < 8 ? `var(--cat-${at + 1})` : "var(--cat-none)";
}

/** Data for a screen. Reloads when files change or when anything `load` reads changes. */
export class Resource<T> {
  value = $state.raw<T>();
  error = $state("");
  #latest = 0;

  constructor(load: () => Promise<T>) {
    $effect(() => {
      void app.version;
      const id = ++this.#latest;
      load().then(
        (value) => {
          if (id !== this.#latest) return;
          this.value = value;
          this.error = "";
        },
        (e) => {
          if (id === this.#latest) this.error = errorText(e);
        },
      );
    });
  }
}
