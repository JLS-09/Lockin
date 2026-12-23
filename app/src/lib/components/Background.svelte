<script lang="ts">
  // A background from the shop, filling the box it's in (which needs a position)
  // behind everything else there. It stands still while `still`, while Lockin
  // isn't the window you're using, and with "reduce motion".
  import { scenes, type Scene } from "$lib/backgrounds/scenes";
  import { play } from "$lib/pets/pets";
  import { look } from "$lib/shop/look.svelte";

  let { id, still = false }: { id: string; still?: boolean } = $props();

  let canvas = $state<HTMLCanvasElement>();
  let width = $state(0);
  let height = $state(0);
  let focused = $state(document.hasFocus());

  const scene = $derived<Scene | null>(width && height ? (scenes[id]?.(width, height) ?? null) : null);

  function draw() {
    // `willReadFrequently` keeps the canvas off the graphics card: a small, slow
    // picture like this isn't worth a layer of its own under the whole week.
    const context = canvas?.getContext("2d", { willReadFrequently: true });
    if (!canvas || !context || !scene) return;
    const sharpness = window.devicePixelRatio;
    canvas.width = Math.round(width * sharpness);
    canvas.height = Math.round(height * sharpness);
    context.scale(sharpness, sharpness);
    const style = getComputedStyle(canvas);
    scene.draw(context, style.getPropertyValue("--text"), style.getPropertyValue("--control"));
  }

  // The first picture, and a new one in the colors of another theme.
  $effect(() => {
    void look.theme;
    draw();
  });

  $effect(() => {
    if (still || !focused || !scene) return;
    const moving = scene;
    return play(
      () => {
        moving.step();
        draw();
        return moving.ms;
      },
      () => {},
    );
  });
</script>

<svelte:window onfocus={() => (focused = true)} onblur={() => (focused = false)} />

{#if scenes[id]}
  <div class="background" bind:clientWidth={width} bind:clientHeight={height} aria-hidden="true">
    <canvas bind:this={canvas}></canvas>
  </div>
{/if}

<style>
  .background {
    position: absolute;
    inset: 0;
    overflow: hidden;
    border-radius: inherit;
    pointer-events: none;
  }

  canvas {
    display: block;
    width: 100%;
    height: 100%;
  }
</style>
