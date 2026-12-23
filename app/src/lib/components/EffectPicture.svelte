<script lang="ts">
  // One moment of an effect, standing still: its card in the shop.
  import { drawEffect, effects } from "$lib/effects/effects";
  import { look } from "$lib/shop/look.svelte";

  let { id }: { id: string } = $props();

  const WIDTH = 150;
  const HEIGHT = 70;
  let canvas = $state<HTMLCanvasElement>();
  const draw = $derived(effects[id]?.make());

  $effect(() => {
    void look.theme; // again in the colors of another theme
    if (!canvas || !draw) return;
    canvas.width = WIDTH * window.devicePixelRatio;
    canvas.height = HEIGHT * window.devicePixelRatio;
    drawEffect(canvas, draw, 0.4, 0.46);
  });
</script>

<canvas bind:this={canvas} style:width="{WIDTH}px" style:height="{HEIGHT}px"></canvas>
