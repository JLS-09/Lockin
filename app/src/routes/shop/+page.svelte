<script lang="ts">
  // The Shop, following its mockup: your points, the items of a category, and
  // "Trying on" with a live preview and the button to buy or use the item.
  // You try things on yourself: a theme with your pet, a pet with your accessory.
  // The cat's coats aren't items of their own here, they're under its preview.
  // Rust decides what you own and can pay (shop.rs), this page shows it.
  import { untrack } from "svelte";
  import { api, type ShopItem, type ShopStatus } from "$lib/api";
  import PetSprite from "$lib/components/PetSprite.svelte";
  import ThemePreview from "$lib/components/ThemePreview.svelte";
  import { formatNumber, t, type Key } from "$lib/i18n/index.svelte";
  import { live } from "$lib/session/live.svelte";
  import { COATS, sheetOf, type Anim } from "$lib/pets/pets";
  import { look } from "$lib/shop/look.svelte";

  const categories = [
    { kind: "theme", label: "shop.themes", note: "shop.themesNote", use: "shop.use", using: "shop.using" },
    { kind: "pet", label: "shop.pets", note: "shop.petsNote", use: "shop.usePet", using: "shop.usingPet" },
    { kind: "accessory", label: "shop.accessories", note: "shop.accessoriesNote", use: "shop.useAccessory", using: "shop.usingAccessory" },
  ] as const;

  /** The pose of each pet on its card. Only the one in the preview moves: a page
   *  full of moving pets made the app lag. */
  const petPoses: Record<string, Anim> = {
    cat: "sit",
    corgi: "happy",
    hedgehog: "walk",
    penguin: "walk",
    raccoon: "sit",
    fox: "sleep",
    redpanda: "sit",
  };
  /** Who wears each accessory on its card. */
  const models: Record<string, { pet: string; pose: Anim }> = {
    beanie: { pet: "cat", pose: "sit" },
    scarf: { pet: "fox", pose: "idle" },
    party: { pet: "corgi", pose: "happy" },
    crown: { pet: "capybara", pose: "idle" },
    helmet: { pet: "redpanda", pose: "walk" },
  };

  let shop = $state<ShopStatus | null>(null);
  let kind = $state<ShopItem["kind"]>("theme");
  let selectedId = $state<string | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let notice = $state<string | null>(null);

  const items = $derived(shop?.items.filter((x) => x.kind === kind) ?? []);
  // Starts on what you use now.
  const selected = $derived(
    items.find((x) => x.id === selectedId) ?? items.find((x) => x.active) ?? items[0],
  );
  const category = $derived(categories.find((x) => x.kind === kind) ?? categories[0]);
  /** "No pet" and "No accessory": those can't walk around or be worn. */
  const nothing = $derived(selected?.id.startsWith("no-") ?? false);
  const balance = $derived(shop?.balance ?? 0);

  const nameOf = (item: ShopItem) => t(`shop.item.${item.id}.name` as Key);
  const descriptionOf = (item: ShopItem) => t(`shop.item.${item.id}.desc` as Key);

  async function load() {
    try {
      shop = await api.shopStatus();
    } catch (e) {
      error = String(e);
    }
  }

  // At first, when a session paid out, and when the cloud sync brought changes.
  $effect(() => {
    void live.points?.balance;
    void live.cloudChanges;
    untrack(() => load());
  });

  function priceLabel(item: ShopItem): string {
    if (item.active) return t("shop.inUse");
    if (item.owned) return t("shop.owned");
    if (item.unlock) return t("shop.achievement");
    return t("points.balance", { points: formatNumber(item.price) });
  }

  function pick(item: ShopItem) {
    selectedId = item.id;
    notice = null;
    error = null;
  }

  async function buy(item: ShopItem) {
    busy = true;
    error = null;
    try {
      await api.buyItem(item.id);
      // Stay on it: the next click uses it.
      selectedId = item.id;
      notice = t("shop.bought", { name: nameOf(item) });
      await Promise.all([load(), live.refreshPoints()]);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  function useCoat(id: string) {
    const coat = shop?.items.find((x) => x.id === id);
    if (coat) use(coat);
  }

  async function use(item: ShopItem) {
    const before = shop?.items.find((x) => x.kind === item.kind && x.active)?.id;
    busy = true;
    error = null;
    notice = null;
    // Feedback first: the new look shows at once, and goes back if saving fails.
    look.apply(item.kind, item.id);
    try {
      await api.useItem(item.id);
    } catch (e) {
      if (before) look.apply(item.kind, before);
      error = String(e);
    }
    if (item.kind === kind) selectedId = item.id;
    await load();
    busy = false;
  }
</script>

<div class="page">
  <header>
    <div class="title">
      <h1>{t("nav.shop")}</h1>
      <span class="sub">{t("shop.subtitle")}</span>
    </div>
    {#if shop}
      <span class="balance">{t("points.balance", { points: formatNumber(balance) })}</span>
    {/if}
  </header>

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  <div class="tabs" role="tablist" aria-label={t("shop.categories")}>
    {#each categories as item (item.kind)}
      <button class="tab" role="tab" aria-selected={kind === item.kind} onclick={() => (kind = item.kind)}>
        {t(item.label)}
      </button>
    {/each}
  </div>

  {#if selected}
    <div class="columns">
      <section class="items" aria-label={t("shop.items")}>
        {#each items as item (item.id)}
          <button class="item" class:on={item === selected} aria-pressed={item === selected} onclick={() => pick(item)}>
            {#if item.kind === "theme"}
              <!-- The theme's own colors: its background, card, accent and text. -->
              <span class="swatch" data-theme={item.id} aria-hidden="true">
                <span class="card-color"></span>
                <span class="accent-color"></span>
                <span class="text-color"></span>
              </span>
            {:else}
              {@const sheet = sheetOf(item.kind === "pet" ? item.id : models[item.id]?.pet, look.coat)}
              {@const pose = (item.kind === "pet" ? petPoses[item.id] : models[item.id]?.pose) ?? "idle"}
              <span class="swatch portrait" aria-hidden="true">
                {#if sheet}
                  <PetSprite {sheet} accessory={item.kind === "accessory" ? item.id : undefined} anim={pose} frame={0} />
                {:else}
                  <svg class="nothing" width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><circle cx="12" cy="12" r="9" /><path d="M5.6 5.6l12.8 12.8" /></svg>
                {/if}
              </span>
            {/if}
            <span class="item-head">
              <span class="name">{nameOf(item)}</span>
              <span class="price" class:owned={item.owned} class:locked={!item.owned && item.unlock}>{priceLabel(item)}</span>
            </span>
            <span class="small">{descriptionOf(item)}</span>
          </button>
        {/each}
      </section>

      <aside class="card" aria-labelledby="try-heading">
        <div class="try-head">
          <h2 id="try-heading">{t("shop.tryingOn", { name: nameOf(selected) })}</h2>
          <span class="small">{t("shop.preview")}</span>
        </div>
        <ThemePreview
          theme={selected.kind === "theme" ? selected.id : look.theme}
          pet={selected.kind === "pet" ? sheetOf(selected.id, look.coat) : (look.pet ?? (selected.kind === "accessory" ? "cat" : null))}
          accessory={selected.kind === "accessory" ? selected.id : look.accessory}
        />
        {#if selected.id === "cat"}
          <div class="coats" role="group" aria-label={t("shop.coat")}>
            <span class="note">{t("shop.coat")}</span>
            {#each COATS as coat (coat.id)}
              <button class="tab coat" aria-pressed={look.coat === coat.id} disabled={busy} onclick={() => useCoat(coat.id)}>
                <span class="coat-color" style:background={coat.color}></span>{t(`shop.item.${coat.id}.name` as Key)}
              </button>
            {/each}
          </div>
        {/if}
        {#if !nothing}<p class="note">{t(category.note)}</p>{/if}
        {#if selected.active}
          <button class="btn wide" disabled>{t(nothing ? "shop.using" : category.using)}</button>
        {:else if selected.owned}
          <button class="btn wide" disabled={busy} onclick={() => use(selected)}>{t(nothing ? "shop.useNothing" : category.use)}</button>
          {#if notice}<span class="small after" role="status">{notice}</span>{/if}
        {:else if selected.unlock}
          <button class="btn wide" disabled>
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><rect x="5" y="11" width="14" height="10" rx="2" /><path d="M8 11V8a4 4 0 0 1 8 0v3" /></svg>
            {t(`shop.unlock.${selected.unlock}` as Key)}
          </button>
        {:else if selected.price <= balance}
          <button class="btn btn-primary wide" disabled={busy} onclick={() => buy(selected)}>
            {t("shop.buy", { points: formatNumber(selected.price) })}
          </button>
          <span class="small after">{t("shop.after", { points: formatNumber(balance - selected.price) })}</span>
        {:else}
          <button class="btn wide" disabled>{t("shop.short", { points: formatNumber(selected.price - balance) })}</button>
        {/if}
      </aside>
    </div>
  {/if}
</div>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3) var(--space-4);
  }

  .title {
    flex: 1 1 auto;
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  h1 {
    font-size: var(--text-lg);
    font-weight: var(--weight-heavy);
    letter-spacing: -0.01em;
  }

  .sub {
    font-size: var(--text-md);
    color: var(--text-muted);
  }

  .balance {
    display: inline-flex;
    align-items: center;
    min-height: 40px;
    padding: 0 14px;
    border-radius: 99px;
    background: var(--surface-2);
    font-size: var(--text-title);
    font-weight: var(--weight-bold);
    font-variant-numeric: tabular-nums;
  }

  .columns {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: var(--space-4);
  }

  .items {
    flex: 999 1 520px;
    min-width: 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
    gap: var(--space-3);
  }

  .item {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--surface-1);
    text-align: left;
    cursor: pointer;
    transition: transform var(--duration-micro) var(--ease-out);
  }

  .item:hover {
    transform: translateY(-2px);
    border-color: var(--border-dashed);
  }

  .item.on {
    border-color: var(--control);
  }

  .swatch {
    height: 72px;
    padding: var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg);
    display: flex;
    align-items: flex-end;
    gap: 6px;
  }

  .card-color,
  .accent-color,
  .text-color {
    width: 28px;
    height: 28px;
    border-radius: 6px;
  }

  .card-color {
    background: var(--surface-1);
    border: 1px solid var(--border);
  }

  .accent-color {
    background: var(--control);
  }

  .text-color {
    background: var(--text);
  }

  .portrait {
    height: 100px;
    justify-content: center;
  }

  .nothing {
    align-self: center;
    color: var(--text-faint);
  }

  .coats {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1);
  }

  .coats .note {
    margin-right: 6px;
  }

  .coat {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 0 10px;
  }

  .coat[aria-pressed="true"] {
    background: var(--surface-active);
    color: var(--text);
  }

  .coat-color {
    width: 12px;
    height: 12px;
    border-radius: 3px;
  }

  .item-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--space-2);
  }

  .name {
    font-size: var(--text-md);
    font-weight: var(--weight-bold);
  }

  .price {
    flex: none;
    font-size: var(--text-base);
    font-variant-numeric: tabular-nums;
  }

  .price.owned {
    color: var(--status-done-text);
  }

  .price.locked {
    color: var(--status-partial);
  }

  .small {
    font-size: var(--text-sm);
    color: var(--text-muted);
  }

  .card {
    flex: 1 1 340px;
    min-width: 0;
    padding: 18px;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--surface-1);
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .try-head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: var(--space-2);
  }

  h2 {
    font-size: var(--text-title);
    font-weight: var(--weight-bold);
  }

  .note {
    font-size: var(--text-base);
    color: var(--text-muted);
  }

  .wide {
    min-height: 40px;
  }

  .wide:disabled {
    opacity: 0.6;
    cursor: default;
  }

  .after {
    text-align: center;
  }

  .error {
    color: var(--status-behind-text);
  }
</style>
