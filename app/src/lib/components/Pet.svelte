<script lang="ts">
  // Your pet, living on the bottom edge of the box it's in. It rests a few
  // seconds, then picks at random: a dash to somewhere else (about half the
  // time), a short walk, sitting down or a nap. Click it, or let `cheers` go up,
  // and it jumps with a heart. While `calm` it only sits and sleeps.
  // Only the pet itself catches clicks, the rest of the box lets them through.
  import { onMount, untrack } from "svelte";
  import PetSprite from "$lib/components/PetSprite.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { HEIGHT, play, SCALE, sheets, WIDTH, type Anim } from "$lib/pets/pets";

  let {
    sheet,
    accessory,
    calm = false,
    cheers = 0,
    start = 40,
  }: {
    sheet: string;
    accessory?: string;
    calm?: boolean;
    cheers?: number;
    /** Where it begins, from the left. */
    start?: number;
  } = $props();

  /** Pixels of the drawing per second. */
  const SPEED = { walk: 22, run: 88 };

  let boxWidth = $state(0);
  let anim = $state<Anim>("sit");
  let frame = $state(0);
  let x = $state(untrack(() => start));
  let facing = $state<1 | -1>(1);

  /** How long it stays in this pose, in ms, and where it's going when it moves. */
  let timeLeft = 1500 + Math.random() * 1500;
  let target = 0;
  /** The break just began: run at once. */
  let eager = false;

  const moving = $derived(anim === "walk" || anim === "run");
  const between = (min: number, max: number) => min + Math.random() * (max - min);

  function pose(next: Anim, min: number, max: number) {
    anim = next;
    frame = 0;
    timeLeft = between(min, max);
  }

  function goTo(place: number, how: "walk" | "run") {
    anim = how;
    frame = 0;
    target = place;
    facing = place > x ? 1 : -1;
  }

  /** What to do now that the last thing is done. */
  function choose() {
    if (calm) {
      if (anim === "sit") pose("sleep", 20_000, 40_000);
      else pose("sit", 3000, 6000);
      return;
    }
    if (moving || anim === "happy") {
      if (Math.random() < 0.55) pose("idle", 1200, 3000);
      else pose("sit", 2500, 5500);
      return;
    }
    const dice = eager ? 0.5 : Math.random();
    eager = false;
    if (dice < 0.1 && anim !== "sleep") pose("sleep", 6000, 11_000);
    else if (dice < 0.2) pose(anim === "sit" ? "idle" : "sit", 2000, 4500);
    else {
      const room = Math.max(0, boxWidth - WIDTH);
      const run = dice < 0.72;
      let place: number;
      if (run && Math.random() < 0.4) place = x < room / 2 ? room : 0;
      else if (run) place = Math.random() * room;
      else place = x + (Math.random() < 0.5 ? -1 : 1) * between(60, 200);
      // Too close to bother: the other way, with more room.
      if (Math.abs(place - x) < 50) place = x < room / 2 ? x + 160 : x - 160;
      goTo(Math.min(room, Math.max(0, place)), run ? "run" : "walk");
    }
  }

  /** The next frame. Returns how long it shows. */
  function step(): number {
    const { frames, ms } = sheets.animations[anim];
    frame = (frame + 1) % frames;
    if (anim === "walk" || anim === "run") {
      const stride = (SPEED[anim] * SCALE * ms) / 1000;
      if (Math.abs(target - x) <= stride) {
        x = target;
        choose();
      } else {
        x += Math.sign(target - x) * stride;
      }
    } else {
      timeLeft -= ms;
      if (timeLeft <= 0) choose();
    }
    return sheets.animations[anim].ms;
  }

  function cheer() {
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    anim = "happy";
    frame = 0;
    const { frames, ms } = sheets.animations.happy;
    timeLeft = 2 * frames * ms;
  }

  onMount(() =>
    play(step, () => {
      anim = "sit";
      frame = 0;
    }),
  );

  // Studying starts: lie down soon. A break starts: off it goes.
  let wasCalm = untrack(() => calm);
  $effect(() => {
    if (calm === wasCalm) return;
    wasCalm = calm;
    eager = !calm;
    timeLeft = 0;
    if (calm && untrack(() => moving)) target = untrack(() => x);
  });

  let cheered = untrack(() => cheers);
  $effect(() => {
    if (cheers === cheered) return;
    cheered = cheers;
    untrack(cheer);
  });

  // A smaller window: it never ends up outside.
  $effect(() => {
    const room = Math.max(0, boxWidth - WIDTH);
    if (boxWidth > 0 && untrack(() => x) > room) x = room;
    target = Math.min(target, room);
  });
</script>

<div class="lane" bind:clientWidth={boxWidth} style:height="{HEIGHT}px">
  <button
    type="button"
    aria-label={t("pet.stroke")}
    onclick={cheer}
    style:transform="translateX({Math.round(x)}px)"
    style:transition={moving ? `transform ${sheets.animations[anim].ms}ms linear` : "none"}
  >
    <PetSprite {sheet} {accessory} {anim} {frame} {facing} />
  </button>
</div>

<style>
  .lane {
    position: relative;
    pointer-events: none;
  }

  button {
    display: block;
    padding: 0;
    border: 0;
    border-radius: var(--radius);
    background: transparent;
    cursor: pointer;
    pointer-events: auto;
    /* A layer of its own. On this box, not on the pictures in it: WebKit smooths a
       picture that is a layer itself, and pixel art gets blurry. */
    will-change: transform;
  }
</style>
