// The shop's effects: what happens where you check something off. An effect
// draws on a small canvas of its own that's gone again within about a second.
//
// Each one is a function that makes up its pieces and returns how to draw them
// at an `age` from 0 (just checked off) to 1 (gone), around the middle of the
// canvas. The shop's cards show that same drawing, halfway.

type Draw = (canvas: CanvasRenderingContext2D, age: number, color: (token: string) => string) => void;

interface Effect {
  /** How long it takes, in ms. */
  ms: number;
  make: () => Draw;
}

/** The canvas is this many pixels wide and high. */
export const SIZE = 240;
const CONFETTI = ["--status-done", "--status-partial", "--status-behind", "--control"];

const between = (min: number, max: number) => min + Math.random() * (max - min);
/** Fast at first, then slower and slower. */
const easeOut = (age: number) => 1 - (1 - age) ** 3;

/** Bits of paper flying all ways, a bit more up than down. */
function confetti(): Draw {
  const pieces = Array.from({ length: 26 }, (_, i) => {
    const angle = (i / 26) * 2 * Math.PI;
    const speed = between(40, 100);
    return {
      x: Math.cos(angle) * speed,
      y: Math.sin(angle) * speed - 30,
      turn: between(0, Math.PI),
      token: CONFETTI[i % CONFETTI.length],
    };
  });
  return (canvas, age, color) => {
    canvas.globalAlpha = 1 - age * age;
    for (const piece of pieces) {
      canvas.save();
      canvas.translate(piece.x * easeOut(age), piece.y * easeOut(age) + 34 * age * age);
      canvas.rotate(piece.turn + age * 4);
      canvas.fillStyle = color(piece.token);
      canvas.fillRect(-3, -2, 6, 4);
      canvas.restore();
    }
  };
}

/** Rings in the accent color, like a drop in water. */
function ripple(): Draw {
  return (canvas, age, color) => {
    canvas.strokeStyle = color("--control");
    for (const delay of [0, 0.18, 0.36]) {
      const own = (age - delay) / (1 - delay);
      if (own <= 0) continue;
      canvas.globalAlpha = (1 - own) * 0.8;
      canvas.lineWidth = 2.5 * (1 - own) + 0.5;
      canvas.beginPath();
      canvas.arc(0, 0, 8 + 62 * easeOut(own), 0, 2 * Math.PI);
      canvas.stroke();
    }
  };
}

/** Four-pointed stars that light up one after the other. */
function sparkles(): Draw {
  const stars = Array.from({ length: 11 }, (_, i) => {
    const angle = (i / 11) * 2 * Math.PI + between(-0.3, 0.3);
    const far = between(18, 62);
    return {
      x: Math.cos(angle) * far,
      y: Math.sin(angle) * far * 0.8,
      size: between(5, 12),
      delay: between(0, 0.5),
      token: i % 3 === 0 ? "--status-partial" : i % 3 === 1 ? "--control" : "--text",
    };
  });
  return (canvas, age, color) => {
    for (const star of stars) {
      const own = (age - star.delay) / 0.5;
      if (own <= 0 || own >= 1) continue;
      const size = star.size * Math.sin(own * Math.PI);
      canvas.globalAlpha = 1;
      canvas.fillStyle = color(star.token);
      canvas.beginPath();
      // Four points, with the sides pulled in to the middle.
      canvas.moveTo(star.x, star.y - size);
      canvas.quadraticCurveTo(star.x, star.y, star.x + size, star.y);
      canvas.quadraticCurveTo(star.x, star.y, star.x, star.y + size);
      canvas.quadraticCurveTo(star.x, star.y, star.x - size, star.y);
      canvas.quadraticCurveTo(star.x, star.y, star.x, star.y - size);
      canvas.fill();
    }
  };
}

/** The pets' pixel heart, a few of them floating up. */
function hearts(): Draw {
  // As in PetSprite.svelte: 7 by 6 pixels, one string per row.
  const rows = [".##.##.", "#######", "#######", ".#####.", "..###..", "...#..."];
  const list = Array.from({ length: 7 }, (_, i) => ({
    x: -45 + i * 15 + between(-5, 5),
    rise: between(40, 95),
    sway: between(0, 2 * Math.PI),
    pixel: Math.random() < 0.4 ? 3 : 2,
    delay: between(0, 0.3),
  }));
  return (canvas, age, color) => {
    for (const heart of list) {
      const own = (age - heart.delay) / (1 - heart.delay);
      if (own <= 0) continue;
      const x = Math.round(heart.x + Math.sin(heart.sway + own * 5) * 5);
      const y = Math.round(18 - heart.rise * easeOut(own));
      canvas.globalAlpha = Math.min(1, 2.2 * (1 - own));
      canvas.fillStyle = color("--pet-heart");
      rows.forEach((row, j) =>
        [...row].forEach((dot, i) => {
          if (dot === "#") canvas.fillRect(x + (i - 3.5) * heart.pixel, y + j * heart.pixel, heart.pixel, heart.pixel);
        }),
      );
      canvas.fillStyle = color("--pet-heart-shine");
      canvas.fillRect(x - 2.5 * heart.pixel, y + heart.pixel, heart.pixel, heart.pixel);
    }
  };
}

/** Three rockets that burst one after the other. */
function fireworks(): Draw {
  const bursts = [
    { x: 0, y: -22, delay: 0, token: "--status-partial", reach: 52 },
    { x: -46, y: 14, delay: 0.2, token: "--control", reach: 40 },
    { x: 44, y: 6, delay: 0.36, token: "--status-behind", reach: 44 },
  ].map((burst) => ({ ...burst, turn: between(0, 1) }));
  const RAYS = 14;
  return (canvas, age, color) => {
    canvas.lineCap = "round";
    canvas.lineWidth = 2.2;
    for (const burst of bursts) {
      const own = (age - burst.delay) / (1 - 0.36);
      if (own <= 0 || own >= 1) continue;
      canvas.globalAlpha = 1 - own * own;
      canvas.strokeStyle = color(burst.token);
      const outside = burst.reach * easeOut(own);
      const inside = burst.reach * easeOut(Math.max(0, own - 0.18));
      canvas.beginPath();
      for (let i = 0; i < RAYS; i += 1) {
        const angle = burst.turn + (i / RAYS) * 2 * Math.PI;
        const [dx, dy] = [Math.cos(angle), Math.sin(angle)];
        const fall = 14 * own * own;
        canvas.moveTo(burst.x + dx * inside, burst.y + dy * inside + fall);
        canvas.lineTo(burst.x + dx * outside, burst.y + dy * outside + fall);
      }
      canvas.stroke();
    }
  };
}

/** By their item in shop.json; "no-effect" has none. */
export const effects: Record<string, Effect> = {
  confetti: { ms: 650, make: confetti },
  ripple: { ms: 700, make: ripple },
  sparkles: { ms: 900, make: sparkles },
  hearts: { ms: 1000, make: hearts },
  fireworks: { ms: 1100, make: fireworks },
};

/** Draw an effect at one age, with its middle in the middle of `canvas`. */
export function drawEffect(canvas: HTMLCanvasElement, draw: Draw, age: number, scale = 1) {
  const context = canvas.getContext("2d");
  if (!context) return;
  const style = getComputedStyle(canvas);
  context.setTransform(1, 0, 0, 1, 0, 0);
  context.clearRect(0, 0, canvas.width, canvas.height);
  context.translate(canvas.width / 2, canvas.height / 2);
  context.scale(window.devicePixelRatio * scale, window.devicePixelRatio * scale);
  draw(context, age, (token) => style.getPropertyValue(token));
}

/** Where you last clicked or pressed a key, and when: that's where you checked it off. */
let last = { x: 0, y: 0, at: -Infinity };

/** Keep track of that. Returns the function that stops it. */
export function followInput(): () => void {
  const onPointer = (event: PointerEvent) => {
    last = { x: event.clientX, y: event.clientY, at: performance.now() };
  };
  const onKey = (event: KeyboardEvent) => {
    // The check of a row is at its left.
    const box = (event.target as Element).getBoundingClientRect();
    last = { x: box.left + Math.min(20, box.width / 2), y: box.top + box.height / 2, at: performance.now() };
  };
  window.addEventListener("pointerdown", onPointer, true);
  window.addEventListener("keydown", onKey, true);
  return () => {
    window.removeEventListener("pointerdown", onPointer, true);
    window.removeEventListener("keydown", onKey, true);
  };
}

/** Play an effect where you just clicked; nothing when you didn't (a session that ended). */
export function playAtInput(id: string) {
  if (performance.now() - last.at < 1000) playEffect(id, last.x, last.y);
}

/** Play an effect around a point of the window. */
export function playEffect(id: string, x: number, y: number) {
  const effect = effects[id];
  if (!effect || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = SIZE * window.devicePixelRatio;
  canvas.style.cssText = `position: fixed; left: ${x - SIZE / 2}px; top: ${y - SIZE / 2}px; width: ${SIZE}px; height: ${SIZE}px; pointer-events: none; z-index: 20`;
  document.body.append(canvas);

  const draw = effect.make();
  const start = performance.now();
  const frame = (time: number) => {
    const age = Math.max(0, time - start) / effect.ms;
    if (age >= 1) {
      canvas.remove();
      return;
    }
    drawEffect(canvas, draw, age);
    requestAnimationFrame(frame);
  };
  requestAnimationFrame(frame);
}
