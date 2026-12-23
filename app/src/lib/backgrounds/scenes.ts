// What the shop's backgrounds look like: a starry sky and rain on glass. Each is
// two pictures on top of each other: one that stands still, and one with what
// moves. Background.svelte puts both on a layer of their own on the graphics
// card, so moving them never redraws the week in front of them.

type Canvas = CanvasRenderingContext2D;

export interface Scene {
  /** The time between two steps, in ms. */
  ms: number;
  /** `ink` is the theme's text color, `accent` its accent color. */
  drawStill(canvas: Canvas, ink: string, accent: string): void;
  drawMoving(canvas: Canvas, ink: string, accent: string): void;
  /** How wide the moving picture is, compared to the box. */
  wide: number;
  /** One step further. Returns how far to shift the moving picture to the left, in
   *  pixels; null when it has to be drawn again instead. */
  step(): number | null;
}

const between = (min: number, max: number) => min + Math.random() * (max - min);

/** A soft glow of the theme's accent color, from the top down. */
function glow(canvas: Canvas, accent: string, width: number, height: number) {
  const fade = canvas.createLinearGradient(0, 0, 0, height);
  fade.addColorStop(0, accent);
  fade.addColorStop(1, "transparent");
  canvas.globalAlpha = 0.09;
  canvas.fillStyle = fade;
  canvas.fillRect(0, 0, width, height);
}

/** Small stars; the near ones drift slowly to the left. */
function stars(width: number, height: number): Scene {
  const list = Array.from({ length: Math.ceil((width * height) / 1900) }, () => {
    const near = Math.random();
    return {
      x: between(0, width),
      y: between(0, height),
      size: 0.6 + near * 0.8,
      light: between(0.3, 0.95),
      moves: near > 0.4,
      /** A few sparkle: a thin cross through the star. */
      sparkles: near > 0.94,
      colored: Math.random() < 0.35,
    };
  });
  const drawStar = (canvas: Canvas, star: (typeof list)[number], x: number, ink: string, accent: string) => {
    canvas.globalAlpha = star.light;
    canvas.fillStyle = star.colored ? accent : ink;
    canvas.beginPath();
    canvas.arc(x, star.y, star.size, 0, 2 * Math.PI);
    canvas.fill();
    if (star.sparkles) {
      canvas.fillRect(x - 5, star.y - 0.4, 10, 0.8);
      canvas.fillRect(x - 0.4, star.y - 5, 0.8, 10);
    }
  };
  /** Pixels per second. */
  const SPEED = 3;
  let shift = 0;
  return {
    ms: 66,
    drawStill(canvas, ink, accent) {
      glow(canvas, accent, width, height);
      for (const star of list) if (!star.moves) drawStar(canvas, star, star.x, ink, accent);
    },
    // Twice beside each other: when the first has gone by, the second is where the
    // first began, and it starts over without a jump.
    wide: 2,
    drawMoving(canvas, ink, accent) {
      for (const star of list) {
        if (!star.moves) continue;
        drawStar(canvas, star, star.x, ink, accent);
        drawStar(canvas, star, star.x + width, ink, accent);
      }
    },
    step() {
      shift = (shift + (SPEED * this.ms) / 1000) % width;
      return shift;
    },
  };
}

/** Drops that sit on the glass, and a few that run down it and leave a trail. */
function rain(width: number, height: number): Scene {
  type Drop = { x: number; y: number; size: number };
  const drop = (y: number, min: number, max: number): Drop => ({
    x: between(0, width),
    y,
    size: between(min, max),
  });
  const resting = Array.from({ length: Math.ceil((width * height) / 2100) }, () =>
    drop(between(0, height), 0.8, 3.4),
  );
  const running = Array.from({ length: Math.ceil(width / 90) }, () => ({
    ...drop(between(0, height), 3, 4.6),
    /** Steps it still hangs in place before it runs on. */
    wait: Math.floor(between(0, 120)),
  }));
  let trail: Drop[] = [];

  const drawDrops = (canvas: Canvas, drops: Drop[], ink: string, accent: string) => {
    for (const one of drops) {
      canvas.globalAlpha = 0.32;
      canvas.fillStyle = accent;
      canvas.beginPath();
      canvas.ellipse(one.x, one.y, one.size, one.size * 1.3, 0, 0, 2 * Math.PI);
      canvas.fill();
      // Light from the top left.
      canvas.globalAlpha = 0.6;
      canvas.fillStyle = ink;
      canvas.beginPath();
      canvas.arc(one.x - one.size * 0.3, one.y - one.size * 0.5, one.size * 0.3, 0, 2 * Math.PI);
      canvas.fill();
    }
  };

  return {
    ms: 33,
    wide: 1,
    drawStill(canvas, ink, accent) {
      glow(canvas, accent, width, height);
      drawDrops(canvas, resting, ink, accent);
    },
    drawMoving(canvas, ink, accent) {
      drawDrops(canvas, [...trail, ...running], ink, accent);
    },
    step() {
      // The trail dries up.
      for (const spot of trail) spot.size -= 0.004;
      trail = trail.filter((spot) => spot.size > 0.5);
      for (const one of running) {
        if (one.wait > 0) {
          one.wait -= 1;
          continue;
        }
        one.y += one.size * 0.35;
        one.x += between(-0.12, 0.12);
        if (Math.random() < 0.05) trail.push({ x: one.x, y: one.y - 5, size: between(0.8, 1.4) });
        if (Math.random() < 0.01) one.wait = Math.floor(between(40, 200));
        if (one.y > height + 6) Object.assign(one, drop(-6, 3, 4.6));
      }
      return null;
    },
  };
}

/** The scenes by their item in shop.json; anything else ("no-background") has none. */
export const scenes: Record<string, (width: number, height: number) => Scene> = { stars, rain };
