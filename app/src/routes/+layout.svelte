<script lang="ts">
  // The frame around every page: global styles, fonts and the sidebar.
  // It also opens the page the tray asks for ("Emergency stop…" → Session) and
  // keeps the language in step with the one saved for the daemon.
  import "@fontsource-variable/inter";
  import "$lib/styles/tokens.css";
  import "$lib/styles/themes.css";
  import "$lib/styles/base.css";
  import "$lib/styles/frames.css";

  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { api } from "$lib/api";
  import Pet from "$lib/components/Pet.svelte";
  import Sidebar from "$lib/components/Sidebar.svelte";
  import { followInput } from "$lib/effects/effects";
  import { i18n } from "$lib/i18n/index.svelte";
  import { live } from "$lib/session/live.svelte";
  import { look } from "$lib/shop/look.svelte";

  let { children } = $props();

  // Follow the running session and the daemon on every page (sidebar, week, session).
  $effect(() => live.follow());

  // The theme and the pet in use: at the start, and when the cloud sync brought changes.
  $effect(() => {
    void live.cloudChanges;
    look.load();
  });

  // On the Session page the pet stays put while you study, until your break.
  const petCalm = $derived(
    page.url.pathname === "/session" && live.current?.state.phase === "working",
  );

  // An effect plays where you checked something off.
  $effect(() => followInput());

  onMount(() => {
    // A language chosen in Settings is saved for the daemon too; that one wins.
    // A choice from before it was saved there (only in this webview) is copied over.
    api
      .settings()
      .then((saved) => {
        const language = saved["language"];
        if (language === "en" || language === "nl") {
          if (language !== i18n.locale) i18n.setLocale(language);
        } else if (i18n.chosen) {
          api.setSetting("language", i18n.locale);
        }
      })
      .catch(() => {});

    // The tray started the app on a page, or asks the open app for one.
    api
      .startupPage()
      .then((name) => {
        if (name) goto(`/${name}`);
      })
      .catch(() => {});
    const stopListening = listen<string>("open-page", (event) => goto(`/${event.payload}`));

    // An invite link (lockin://invite/<code>) started the app, or was clicked while it's open.
    const openInvite = (code: string) => goto(`/settings?invite=${encodeURIComponent(code)}#account`);
    api
      .startupInvite()
      .then((code) => {
        if (code) openInvite(code);
      })
      .catch(() => {});
    const stopInvites = listen<string>("open-invite", (event) => openInvite(event.payload));
    return () => {
      stopListening.then((stop) => stop());
      stopInvites.then((stop) => stop());
    };
  });

  // Keep <html lang> in step with the chosen language (screen readers, hyphenation).
  $effect(() => {
    document.documentElement.lang = i18n.locale;
  });
</script>

<div class="app">
  <Sidebar />
  <div class="stage">
    <main class:with-pet={look.pet}>
      {@render children()}
    </main>
    {#if look.pet}
      <div class="pet">
        <Pet sheet={look.pet} accessory={look.accessory} calm={petCalm} cheers={look.cheers} />
      </div>
    {/if}
  </div>
</div>

<style>
  .app {
    height: 100%;
    display: grid;
    grid-template-columns: 232px minmax(0, 1fr);
  }

  .stage {
    position: relative;
    min-width: 0;
    min-height: 0;
  }

  /* In front of the page, beside its scrollbar, but under the "Undo" toasts. */
  .pet {
    position: absolute;
    left: 0;
    right: var(--space-3);
    bottom: 0;
    z-index: 5;
    pointer-events: none;
  }

  main {
    height: 100%;
    overflow-y: auto;
    /* Containing block for .visually-hidden text, so it scrolls with the page. */
    position: relative;
    padding: var(--space-5) 28px;
  }

  /* Room under the page, so the pet never has to stand on its last lines. */
  main.with-pet {
    padding-bottom: 72px;
  }
</style>
