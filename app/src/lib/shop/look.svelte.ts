// What you use from the shop: the theme, your pet (with the cat's coat) and its
// accessory, the background, the effect and the borders. Which ones is in the database (and syncs with your other computer).
//
// A theme is a set of values for the color tokens (styles/themes.css), switched
// by `data-theme` on <html>. The last one is also remembered in this webview, so
// the app starts in the right colors at once instead of flashing dark first.

import { api, type ShopItem } from "$lib/api";
import { confettiAtInput } from "$lib/effects/confetti";
import { sheetOf } from "$lib/pets/pets";

const STORAGE_KEY = "lockin.theme";

class Look {
  /** The item in use of each kind, by its id in shop.json. */
  #inUse = $state<Partial<Record<ShopItem["kind"], string>>>({ theme: "dark" });
  /** Goes up when there's something to be happy about: the pet jumps. */
  cheers = $state(0);

  constructor() {
    try {
      this.apply("theme", localStorage.getItem(STORAGE_KEY) ?? "dark");
    } catch {
      // No storage: the database's answer follows in a moment.
    }
  }

  get theme(): string {
    return this.#inUse.theme ?? "dark";
  }

  /** The sprite sheet of your pet, or null without one (or while it's loading). */
  get pet(): string | null {
    return sheetOf(this.#inUse.pet, this.#inUse.coat);
  }

  /** The id of your pet's accessory; "no-accessory" without one. */
  get accessory(): string {
    return this.#inUse.accessory ?? "no-accessory";
  }

  get coat(): string {
    return this.#inUse.coat ?? "coat-orange";
  }

  /** The background's id in backgrounds/scenes.ts; "no-background" without one. */
  get background(): string {
    return this.#inUse.background ?? "no-background";
  }

  /** Pixel corners on the blocks of the week instead of round ones. */
  get pixelCorners(): boolean {
    return this.#inUse.border === "pixel";
  }

  /** Show an item everywhere. Only what it looks like: `api.useItem` saves it. */
  apply(kind: ShopItem["kind"], id: string) {
    this.#inUse[kind] = id;
    if (kind !== "theme") return;
    document.documentElement.dataset.theme = id;
    try {
      localStorage.setItem(STORAGE_KEY, id);
    } catch {
      // Then the next start begins dark for a moment.
    }
  }

  /** Read what's in use. */
  async load() {
    try {
      const { items } = await api.shopStatus();
      for (const item of items) if (item.active) this.apply(item.kind, item.id);
    } catch {
      // Keep what shows now.
    }
  }

  /** You checked something off or finished a session. */
  cheer() {
    this.cheers += 1;
    if (this.#inUse.effect === "confetti") confettiAtInput();
  }
}

export const look = new Look();
