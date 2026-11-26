<script lang="ts">
  // Settings → Account. Not in the mockups; built from the panels' and the
  // deadline dialog's pieces. Logged out: "Log in" or "Create account" (with an
  // invite code); logged in: the email and "Log out". The login itself stays in
  // Rust (~/.config/lockin/account.json); this panel only learns the email.
  // An invite link (lockin://invite/K7QM-2XWD) opens Settings with ?invite=,
  // which arrives here as `invite` and opens "Create account" with the code.
  // Logged in, it also shows the cloud sync (phase 5 step 4): when it last
  // worked, what's waiting, a problem, and Sync now (the daemon syncs). When
  // this computer's data syncs with another account, it offers to log out or
  // to add everything here to the account logged in now.
  import { api, type Account } from "$lib/api";
  import { formatAgo, t, tn, type Key } from "$lib/i18n/index.svelte";
  import { live } from "$lib/session/live.svelte";

  let { invite = null }: { invite?: string | null } = $props();

  type Mode = "logIn" | "signUp";

  let account = $state<Account | null>(null);
  let loaded = $state(false);
  let mode = $state<Mode>("logIn");
  let email = $state("");
  let password = $state("");
  let inviteCode = $state("");
  let busy = $state(false);
  let problem = $state<string | null>(null);
  let notice = $state<string | null>(null);

  api
    .account()
    .then((found) => {
      account = found;
      loaded = true;
    })
    .catch((e) => (problem = String(e)));

  // A code from an invite link: straight to "Create account", filled in.
  $effect(() => {
    if (invite) {
      mode = "signUp";
      inviteCode = formatCode(invite);
      notice = t("account.inviteFromLink");
      // Also when Settings was already open.
      document.getElementById("account")?.scrollIntoView({ block: "start" });
    }
  });

  /** "K7QM2XWD" → "K7QM-2XWD", as the invite shows it. */
  function formatCode(code: string): string {
    const clean = code.toUpperCase().replace(/[^A-Z0-9]/g, "");
    return clean.length === 8 ? `${clean.slice(0, 4)}-${clean.slice(4)}` : clean;
  }

  /** Rust sends known errors as their translation key. */
  function errorText(error: unknown): string {
    const text = String(error);
    return text.startsWith("account.error.") || text.startsWith("sync.error.") ? t(text as Key) : text;
  }

  let confirmingStartOver = $state(false);
  let syncMessage = $state<{ text: string; error: boolean } | null>(null);

  // The sync row's main line: what the sync is doing or last did.
  const syncLine = $derived.by(() => {
    const cloud = live.cloud;
    if (live.syncing) return t("sync.syncing");
    if (cloud?.lastError) return errorText(cloud.lastError);
    if (cloud?.lastSyncAt) return t("sync.synced", { ago: formatAgo(new Date(cloud.lastSyncAt), live.now) });
    return t("sync.never");
  });
  const syncProblem = $derived(!live.syncing && !!live.cloud?.lastError);
  const syncSub = $derived.by(() => {
    if (!live.daemon) return t("sync.noDaemon");
    const waiting = live.cloud?.waiting ?? 0;
    return waiting > 0 ? tn("sync.waiting", waiting) : t("sync.upToDate");
  });

  async function syncNow() {
    syncMessage = null;
    const { report, error } = await live.syncNow();
    if (error) syncMessage = { text: errorText(error), error: true };
    else if (report && report.sent + report.received > 0)
      syncMessage = { text: t("sync.result", { sent: report.sent, received: report.received }), error: false };
    else syncMessage = { text: t("sync.nothingNew"), error: false };
  }

  /** After logging in: show the sync, and sync right away when the daemon runs. */
  async function afterLogin() {
    await live.refreshCloud();
    if (live.daemon && !live.cloud?.otherAccount) void syncNow();
  }

  async function startOver() {
    busy = true;
    try {
      await api.syncStartOver();
      confirmingStartOver = false;
      await live.refreshCloud();
      if (live.daemon) await syncNow();
    } catch (e) {
      problem = String(e);
    } finally {
      busy = false;
    }
  }

  function choose(next: Mode) {
    mode = next;
    problem = null;
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    problem = null;
    if (!email.trim() || !password) {
      problem = t("account.missing");
      return;
    }
    if (mode === "signUp" && !inviteCode.trim()) {
      problem = t("account.missingInvite");
      return;
    }
    busy = true;
    try {
      account =
        mode === "signUp"
          ? await api.signUp(email, password, inviteCode)
          : await api.logIn(email, password);
      notice = mode === "signUp" ? t("account.signedUp") : null;
      password = "";
      inviteCode = "";
      void afterLogin();
    } catch (e) {
      problem = errorText(e);
    } finally {
      busy = false;
    }
  }

  async function logOut() {
    busy = true;
    try {
      await api.logOut();
      email = account?.email ?? "";
      account = null;
      mode = "logIn";
      notice = null;
      syncMessage = null;
      confirmingStartOver = false;
      await live.refreshCloud();
    } catch (e) {
      problem = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<section class="panel" id="account" aria-labelledby="account-heading">
  <div class="panel-head">
    <h2 class="panel-title" id="account-heading">{t("account.label")}</h2>
  </div>

  {#if !loaded}
    {#if problem}<p class="panel-hint error" role="alert">{problem}</p>{/if}
  {:else if account}
    <div class="row">
      <svg class="icon" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="8" r="4" /><path d="M4 21c0-4 3.6-7 8-7s8 3 8 7" /></svg>
      <span class="text">
        <span class="ellipsis" title={account.email}>{t("account.loggedInAs", { email: account.email })}</span>
        <span class="sub">{t("account.loggedInHint")}</span>
      </span>
      <button class="btn btn-small" disabled={busy} onclick={logOut}>{t("account.logOut")}</button>
    </div>

    {#if live.cloud?.otherAccount}
      <!-- This computer's data belongs to another account: nothing syncs until a choice. -->
      <div class="row other">
        <svg class="icon warn" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3l9 16H3zM12 10v4M12 17v.5" /></svg>
        <span class="text">
          <span class="problem-line">{t("sync.otherAccount")}</span>
          <span class="sub">{t("sync.otherAccountHint", { email: account.email })}</span>
          {#if confirmingStartOver}
            <span class="confirm">
              <span>{t("sync.confirmStartOver", { email: account.email })}</span>
              <button class="btn btn-small btn-primary" disabled={busy} onclick={startOver}>{t("sync.add")}</button>
              <button class="btn btn-small" onclick={() => (confirmingStartOver = false)}>{t("sync.cancel")}</button>
            </span>
          {:else}
            <span class="confirm">
              <button class="btn btn-small" disabled={busy} onclick={() => (confirmingStartOver = true)}>
                <span class="ellipsis" title={account.email}>{t("sync.useThisAccount", { email: account.email })}</span>
              </button>
            </span>
          {/if}
        </span>
      </div>
    {:else if live.cloud}
      <div class="row">
        {#if syncProblem}
          <svg class="icon warn" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3l9 16H3zM12 10v4M12 17v.5" /></svg>
        {:else}
          <svg class="icon" class:spin={live.syncing} width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M7 18h10a4 4 0 0 0 .5-7.97A6 6 0 0 0 6 9a4.5 4.5 0 0 0 1 9z" /></svg>
        {/if}
        <span class="text">
          <span class="ellipsis" class:problem-line={syncProblem} title={syncLine}>{syncLine}</span>
          <span class="sub">{syncSub}</span>
        </span>
        <button class="btn btn-small" disabled={busy || live.syncing || !live.daemon} onclick={syncNow}>{t("sync.now")}</button>
      </div>
      {#if syncMessage}
        <p class="panel-hint" class:error={syncMessage.error} role="status">{syncMessage.text}</p>
      {/if}
    {/if}

    {#if notice}<p class="panel-hint" role="status">{notice}</p>{/if}
    {#if problem}<p class="panel-hint error" role="alert">{problem}</p>{/if}
  {:else}
    <p class="intro">{t("account.intro")}</p>

    <div class="choice" role="group" aria-label={t("account.label")}>
      <button class="btn btn-small" class:btn-primary={mode === "logIn"} aria-pressed={mode === "logIn"} onclick={() => choose("logIn")}>
        {t("account.logIn")}
      </button>
      <button class="btn btn-small" class:btn-primary={mode === "signUp"} aria-pressed={mode === "signUp"} onclick={() => choose("signUp")}>
        {t("account.signUp")}
      </button>
    </div>

    <!-- novalidate: our own message under the fields, not the browser's bubble. -->
    <form novalidate onsubmit={submit}>
      <label class="field">
        <span class="label">{t("account.email")}</span>
        <input type="email" bind:value={email} autocomplete="username" spellcheck="false" />
      </label>
      <label class="field">
        <span class="label">{t("account.password")}</span>
        <input
          type="password"
          bind:value={password}
          autocomplete={mode === "signUp" ? "new-password" : "current-password"}
        />
        {#if mode === "signUp"}<span class="sub">{t("account.passwordHint")}</span>{/if}
      </label>
      {#if mode === "signUp"}
        <label class="field">
          <span class="label">{t("account.invite")}</span>
          <input
            class="code"
            bind:value={inviteCode}
            placeholder="K7QM-2XWD"
            autocomplete="off"
            spellcheck="false"
            onblur={() => (inviteCode = formatCode(inviteCode))}
          />
        </label>
      {/if}

      {#if notice && mode === "signUp"}<p class="hint" role="status">{notice}</p>{/if}
      {#if problem}<p class="problem" role="alert">{problem}</p>{/if}

      <div class="buttons">
        <button type="submit" class="btn btn-primary" disabled={busy}>
          {t(mode === "signUp" ? "account.signUp" : "account.logIn")}
        </button>
      </div>
      {#if mode === "logIn"}<p class="sub">{t("account.forgot")}</p>{/if}
    </form>
  {/if}
</section>

<style>
  .intro {
    padding: 0 10px var(--space-3);
    font-size: var(--text-sm);
    color: var(--text-muted);
  }

  .choice {
    display: flex;
    gap: var(--space-2);
    padding: 0 10px var(--space-3);
  }

  form {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    max-width: 380px;
    padding: 0 10px var(--space-2);
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }

  .label {
    font-size: var(--text-sm);
    color: var(--text-muted);
  }

  input {
    height: 36px;
    padding: 0 10px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius);
    background: var(--bg);
    font-size: var(--text-md);
  }

  input::placeholder {
    color: var(--text-faint);
  }

  input:focus {
    outline: none;
    border-color: var(--control);
  }

  .code {
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .btn-small {
    flex: none;
    min-height: 32px;
    padding: 0 12px;
    font-size: var(--text-sm);
  }

  .btn:disabled {
    opacity: 0.5;
    cursor: default;
  }

  .buttons {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }

  .btn {
    white-space: nowrap;
  }

  .row {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-height: 48px;
    padding: 4px 10px;
  }

  .icon {
    flex: none;
    color: var(--text-faint);
  }

  .icon.warn {
    color: var(--status-behind);
  }

  /* While syncing: the cloud fades gently (opacity only, none with reduce motion). */
  .icon.spin {
    animation: pulse 2s ease-in-out infinite;
  }

  @keyframes pulse {
    50% {
      opacity: 0.4;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .icon.spin {
      animation: none;
    }
  }

  .row.other {
    align-items: flex-start;
    padding-top: var(--space-2);
  }

  .problem-line {
    color: var(--status-behind);
  }

  .confirm {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    margin-top: var(--space-2);
    font-size: var(--text-sm);
    color: var(--text-muted);
  }

  .confirm .btn {
    max-width: 100%;
  }

  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .ellipsis {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .sub,
  .hint {
    font-size: var(--text-sm);
    color: var(--text-muted);
  }

  .problem,
  .error {
    font-size: var(--text-sm);
    color: var(--status-behind);
  }
</style>
