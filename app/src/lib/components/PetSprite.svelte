<script lang="ts">
  // One frame of a pet, with its accessory, and a heart when it's happy or a "z"
  // when it sleeps. The sheet slides behind a window of one frame.
  import { HEIGHT, imageOf, SCALE, sheets, WIDTH, type Anim } from "$lib/pets/pets";

  let {
    sheet,
    accessory = "no-accessory",
    anim,
    frame,
    facing = 1,
  }: {
    /** The pet's name in pets.json. */
    sheet: string;
    /** An accessory's name in pets.json; anything else is none. */
    accessory?: string;
    anim: Anim;
    frame: number;
    /** 1 = to the right, as it's drawn; -1 = to the left. */
    facing?: 1 | -1;
  } = $props();

  /** The heart and the "z" are 7 by 7 pixels. */
  const SIGN = 7;

  const pet = $derived(sheets.pets[sheet]);
  const row = $derived(sheets.animations[anim].row);
  const head = $derived(pet.head[anim][frame] ?? pet.head[anim][0]);
  const worn = $derived(sheets.accessories[accessory]);
  // Beside the head, on the side it faces; the "z" bobs up and down.
  const signX = $derived(facing > 0 ? head[0] + SIGN : sheets.frame[0] - head[0] - 2 * SIGN);
  const signY = $derived(head[1] - SIGN - (anim === "sleep" ? frame % 2 : 0));
</script>

<span class="pet" style:width="{WIDTH}px" style:height="{HEIGHT}px">
  <span class="body" style:transform="scaleX({facing})">
    <span class="window">
      <img
        src={imageOf(pet.sheet)}
        alt=""
        draggable="false"
        style:width="{WIDTH * sheets.columns}px"
        style:transform="translate({-frame * WIDTH}px, {-row * HEIGHT}px)"
      />
    </span>
    {#if worn}
      <img
        class="worn"
        src={imageOf(worn.image)}
        alt=""
        draggable="false"
        style:width="{worn.size[0] * SCALE}px"
        style:transform="translate({(head[0] - worn.anchor[0]) * SCALE}px, {(head[1] - worn.anchor[1]) * SCALE}px)"
      />
    {/if}
  </span>
  {#if anim === "happy" || anim === "sleep"}
    <svg
      width={SIGN * SCALE}
      height={SIGN * SCALE}
      viewBox="0 0 7 7"
      shape-rendering="crispEdges"
      aria-hidden="true"
      style:transform="translate({signX * SCALE}px, {signY * SCALE}px)"
    >
      {#if anim === "happy"}
        <path class="heart" d="M1 0h2v1h1V0h2v1h1v2H6v1H5v1H4v1H3V5H2V4H1V3H0V1h1z" />
        <path class="shine" d="M1 1h1v1H1z" />
      {:else}
        <path class="z" d="M0 2h4v1H3v1H2v1h2v1H0V5h1V4h1V3H0zM5 0h2v1H6v1h1v1H5z" />
      {/if}
    </svg>
  {/if}
</span>

<style>
  .pet,
  .body,
  .window {
    display: block;
    position: relative;
  }

  .body,
  .window {
    width: 100%;
    height: 100%;
  }

  .window {
    overflow: hidden;
  }

  img,
  svg {
    position: absolute;
    left: 0;
    top: 0;
  }

  img {
    height: auto;
    max-width: none;
    image-rendering: pixelated;
  }

  .heart {
    fill: var(--pet-heart);
  }

  .shine {
    fill: var(--pet-heart-shine);
  }

  .z {
    fill: var(--text-muted);
  }
</style>
