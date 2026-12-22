// The theme in use. A theme is a set of values for the color tokens
// (styles/themes.css), switched by `data-theme` on <html>.
//
// Which one you use is in the database (and syncs with your other computer).
// The last one is also remembered in this webview, so the app starts in the
// right colors at once instead of flashing dark first.

import { api } from "$lib/api";

const STORAGE_KEY = "lockin.theme";

class Theme {
  #id = "dark";

  constructor() {
    try {
      this.apply(localStorage.getItem(STORAGE_KEY) ?? "dark");
    } catch {
      // No storage: the database's answer follows in a moment.
    }
  }

  /** Show a theme everywhere. Only what it looks like: `api.useItem` saves it. */
  apply(id: string) {
    this.#id = id;
    document.documentElement.dataset.theme = id;
    try {
      localStorage.setItem(STORAGE_KEY, id);
    } catch {
      // Then the next start begins dark for a moment.
    }
  }

  /** Read which theme is in use. */
  async load() {
    try {
      const { items } = await api.shopStatus();
      const active = items.find((x) => x.kind === "theme" && x.active);
      if (active && active.id !== this.#id) this.apply(active.id);
    } catch {
      // Keep the one that shows now.
    }
  }
}

export const theme = new Theme();
