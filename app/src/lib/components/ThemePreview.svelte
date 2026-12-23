<script lang="ts">
  // "Trying on" in the shop, from the Shop mockup: a tiny week view in a theme's
  // own colors. The box has the theme's data-theme, so everything in it uses the
  // real tokens and always looks like the app will. A pet runs along its bottom.
  import Background from "$lib/components/Background.svelte";
  import Pet from "$lib/components/Pet.svelte";
  import StatusIcon from "$lib/components/StatusIcon.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { frameClass } from "$lib/shop/look.svelte";

  let {
    theme,
    pet,
    accessory,
    background,
    border,
  }: {
    theme: string;
    /** Its sprite sheet; null for none. */
    pet: string | null;
    accessory: string;
    background: string;
    border: string;
  } = $props();

  const frame = $derived(frameClass(border));
</script>

<div class="preview" data-theme={theme}>
  {#key theme}<Background id={background} />{/key}
  <div class="head">
    <span class="week">{t("shop.previewWeek")}</span>
    <span class="button">+ {t("week.newSession")}</span>
  </div>
  <div class="blocks">
    <div class="block {frame}" style="--course: #3987e5">
      <span class="name"><span class="ellipsis">Databanken</span> <StatusIcon status="done" size={14} /></span>
      <span class="sub">HOC 08:30</span>
    </div>
    <div class="block {frame}" style="--course: #d55181">
      <span class="name">BS <StatusIcon status="behind" size={14} /></span>
      <span class="sub">HOC 10:00</span>
    </div>
    <div class="block session {frame}">
      <span class="name">{t("shop.previewStudy")}</span>
      <span class="sub">{t("shop.previewLeft", { time: "1:10" })}</span>
    </div>
  </div>
  <div class="floor">
    {#if pet}<Pet sheet={pet} {accessory} />{/if}
  </div>
</div>

<style>
  .preview {
    position: relative;
    padding: 14px;
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  /* Room for the pet, and for a hat on it. */
  .floor {
    height: 64px;
    margin: var(--space-3) -14px -14px;
  }

  /* In front of the background. */
  .head,
  .blocks,
  .floor {
    position: relative;
  }

  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .week {
    font-size: var(--text-md);
    font-weight: var(--weight-heavy);
  }

  .button {
    padding: var(--space-1) 10px;
    border-radius: 6px;
    background: var(--control);
    color: var(--control-text);
    font-size: var(--text-sm);
    font-weight: var(--weight-bold);
  }

  .blocks {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 6px;
  }

  .block {
    height: 70px;
    padding: var(--space-2);
    border-radius: var(--radius);
    --fill: color-mix(in srgb, var(--course) var(--course-tint), var(--bg));
    --edge: color-mix(in srgb, var(--course) 55%, var(--bg));
    background: var(--fill);
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .block.session {
    --fill: var(--session-live-surface);
    --edge: var(--status-active);
    border: 1.5px solid var(--edge);
  }

  .name {
    display: flex;
    justify-content: space-between;
    gap: var(--space-1);
    font-size: var(--text-sm);
    font-weight: var(--weight-bold);
  }

  .ellipsis {
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .sub {
    font-size: var(--text-sm);
    color: var(--text-muted);
  }
</style>
