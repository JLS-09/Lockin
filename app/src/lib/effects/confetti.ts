// "Confetti check" from the shop: a small burst where you checked something off.
// It draws on a small canvas of its own that's gone again after half a second.

const SIZE = 200;
const PIECES = 26;
const DURATION = 650;
const COLORS = ["--status-done", "--status-partial", "--status-behind", "--control"];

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

/** A burst where you just clicked; nothing when you didn't (a session that ended). */
export function confettiAtInput() {
  if (performance.now() - last.at < 1000) confetti(last.x, last.y);
}

/** A burst around a point of the window. */
export function confetti(x: number, y: number) {
  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const canvas = document.createElement("canvas");
  const sharpness = window.devicePixelRatio;
  canvas.width = canvas.height = SIZE * sharpness;
  canvas.style.cssText = `position: fixed; left: ${x - SIZE / 2}px; top: ${y - SIZE / 2}px; width: ${SIZE}px; height: ${SIZE}px; pointer-events: none; z-index: 20`;
  const context = canvas.getContext("2d");
  if (!context) return;
  context.scale(sharpness, sharpness);
  document.body.append(canvas);

  const style = getComputedStyle(document.documentElement);
  const pieces = Array.from({ length: PIECES }, (_, i) => {
    // All around, a bit more up than down.
    const angle = (i / PIECES) * 2 * Math.PI;
    const speed = 40 + Math.random() * 60;
    return {
      vx: Math.cos(angle) * speed,
      vy: Math.sin(angle) * speed - 30,
      turn: Math.random() * Math.PI,
      color: style.getPropertyValue(COLORS[i % COLORS.length]),
    };
  });

  const start = performance.now();
  const frame = (time: number) => {
    const age = Math.max(0, time - start) / DURATION;
    if (age >= 1) {
      canvas.remove();
      return;
    }
    context.clearRect(0, 0, SIZE, SIZE);
    context.globalAlpha = 1 - age * age;
    const spread = 1 - (1 - age) ** 3; // fast at first, then it hangs
    for (const piece of pieces) {
      context.save();
      context.translate(SIZE / 2 + piece.vx * spread, SIZE / 2 + piece.vy * spread + 34 * age * age);
      context.rotate(piece.turn + age * 4);
      context.fillStyle = piece.color;
      context.fillRect(-3, -2, 6, 4);
      context.restore();
    }
    requestAnimationFrame(frame);
  };
  requestAnimationFrame(frame);
}
