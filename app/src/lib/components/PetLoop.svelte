<script lang="ts">
  // A pet that stays where it is and repeats one animation: the shop's items.
  import PetSprite from "$lib/components/PetSprite.svelte";
  import { play, sheets, type Anim } from "$lib/pets/pets";

  let { sheet, accessory, anim }: { sheet: string; accessory?: string; anim: Anim } = $props();

  let count = $state(0);
  const frame = $derived(count % sheets.animations[anim].frames);

  function step(): number {
    count += 1;
    return sheets.animations[anim].ms;
  }

  // Not when only `anim` changes: the next step uses the new one by itself.
  $effect(() => play(() => step(), () => (count = 0)));
</script>

<PetSprite {sheet} {accessory} {anim} {frame} />
