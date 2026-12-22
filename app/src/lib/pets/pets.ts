// The pets' drawings. tools/gen_pets.py makes them: one sprite sheet (PNG) per
// pet with a row per animation and a column per frame, the accessories, and
// pets.json with the frame times and where the head is in every frame. All pets
// share one grid, so nothing here is about one pet.

import data from "$lib/assets/pets/pets.json";

export type Anim = "idle" | "walk" | "run" | "sit" | "sleep" | "happy";
/** A position in a frame, in the drawing's own pixels. */
type Point = [x: number, y: number];

interface Sheets {
  frame: Point;
  columns: number;
  animations: Record<Anim, { row: number; frames: number; ms: number }>;
  /** `head`: the middle of the top of the head, per frame. */
  pets: Record<string, { sheet: string; head: Record<Anim, Point[]> }>;
  /** `anchor`: the pixel of the accessory that goes on the head's. */
  accessories: Record<string, { image: string; size: Point; anchor: Point }>;
}

export const sheets = data as unknown as Sheets;

/** Every drawing's address, by its file name. */
const images: Record<string, string> = import.meta.glob("$lib/assets/pets/*.png", {
  eager: true,
  import: "default",
  query: "?url",
});

export function imageOf(file: string): string {
  const path = Object.keys(images).find((x) => x.endsWith(`/${file}`));
  return path ? images[path] : "";
}

/** One pixel of a drawing is this many pixels on the screen. */
export const SCALE = 2;
export const WIDTH = sheets.frame[0] * SCALE;
export const HEIGHT = sheets.frame[1] * SCALE;

/** The cat's coats: the item in shop.json, its sprite sheet, and its color for the button. */
export const COATS = [
  { id: "coat-orange", sheet: "cat", color: "#e8964a" },
  { id: "coat-black", sheet: "cat-black", color: "#4a4d5c" },
  { id: "coat-grey", sheet: "cat-grey", color: "#9aa3b3" },
];

/** The sprite sheet of a pet from the shop; null for "no-pet". */
export function sheetOf(petId: string | undefined, coatId: string | undefined): string | null {
  if (petId === "cat") return COATS.find((x) => x.id === coatId)?.sheet ?? "cat";
  return petId && petId in sheets.pets ? petId : null;
}

/**
 * Keep something moving: `step` shows the next frame and answers after how many
 * milliseconds the one after it comes. Stops while the window is hidden. With
 * "reduce motion" nothing moves: `rest` shows the pose to stay in.
 * Returns the function that ends it (for an $effect).
 */
export function play(step: () => number, rest: () => void): () => void {
  const reduced = window.matchMedia("(prefers-reduced-motion: reduce)");
  let timer: ReturnType<typeof setTimeout> | undefined;
  const run = () => (timer = setTimeout(run, step()));
  const update = () => {
    clearTimeout(timer);
    if (reduced.matches) rest();
    else if (!document.hidden) run();
  };
  document.addEventListener("visibilitychange", update);
  reduced.addEventListener("change", update);
  update();
  return () => {
    clearTimeout(timer);
    document.removeEventListener("visibilitychange", update);
    reduced.removeEventListener("change", update);
  };
}
