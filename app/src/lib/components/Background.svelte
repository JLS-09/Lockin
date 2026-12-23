<script lang="ts">
  // A background from the shop, filling the box it's in (which needs a position)
  // behind everything else there. It stands still while `still`, while Lockin
  // isn't the window you're using, and with "reduce motion".
  import { scenes, type Scene } from "$lib/backgrounds/scenes";
  import { play } from "$lib/pets/pets";
  import { look } from "$lib/shop/look.svelte";

  let { id, still = false }: { id: string; still?: boolean } = $props();

  let stillCanvas = $state<HTMLCanvasElement>();
  let movingCanvas = $state<HTMLCanvasElement>();
  let width = $state(0);
  let height = $state(0);
  let shift = $state(0);
  let focused = $state(document.hasFocus());
  let colors = { ink: "", accent: "" };

  const scene = $derived<Scene | null>(width && height ? (scenes[id]?.(width, height) ?? null) : null);

  /** An empty canvas of this many box widths, sharp on every screen. */
  function blank(canvas: HTMLCanvasElement, wide: number): CanvasRenderingContext2D | null {
    const sharpness = window.devicePixelRatio;
    canvas.width = Math.round(width * wide * sharpness);
    canvas.height = Math.round(height * sharpness);
    const context = canvas.getContext("2d");
    context?.scale(sharpness, sharpness);
    return context;
  }

  // Both pictures, and again in the colors of another theme.
  $effect(() => {
    void look.theme;
    if (!scene || !stillCanvas || !movingCanvas) return;
    const style = getComputedStyle(stillCanvas);
    colors = { ink: style.getPropertyValue("--text"), accent: style.getPropertyValue("--control") };
    const back = blank(stillCanvas, 1);
    const front = blank(movingCanvas, scene.wide);
    if (back) scene.drawStill(back, colors.ink, colors.accent);
    if (front) scene.drawMoving(front, colors.ink, colors.accent);
  });

  $effect(() => {
    if (still || !focused || !scene) return;
    const moving = scene;
    return play(
      () => {
        const next = moving.step();
        const context = movingCanvas?.getContext("2d");
        if (next !== null) shift = next;
        else if (context) {
          context.clearRect(0, 0, width, height);
          moving.drawMoving(context, colors.ink, colors.accent);
        }
        return moving.ms;
      },
      () => {},
    );
  });
</script>

<svelte:window onfocus={() => (focused = true)} onblur={() => (focused = false)} />

{#if scenes[id]}
  <div class="background" bind:clientWidth={width} bind:clientHeight={height} aria-hidden="true">
    <div class="picture"><canvas bind:this={stillCanvas} style:width="{width}px"></canvas></div>
    <div class="picture" style:transform="translateX({-shift}px)">
      <canvas bind:this={movingCanvas} style:width="{width * (scene?.wide ?? 1)}px"></canvas>
    </div>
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

  .picture {
    position: absolute;
    inset: 0;
    will-change: transform;
  }

  canvas {
    display: block;
    height: 100%;
  }
</style>
