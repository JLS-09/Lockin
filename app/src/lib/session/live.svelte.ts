// The running study session and the daemon's status, shared by the sidebar,
// the week grid and the Session page.
//
// The daemon runs the session; the app only shows it and asks for changes.
// While a session runs, its state is read from the database every second, so
// the timer and the break credit are always what Rust works out (no copy of the
// rules here). Without one, every few seconds, to notice when one starts.
// The daemon is asked whether it's running every 15 seconds, and the cloud
// sync's status (read from the database) comes along. When a sync brought rows
// from another computer, `cloudChanges` goes up: pages that show data reload.
// Your points and streak are read then too, and when a session starts or ends.
//
// The emergency stop is held open in the daemon: while it's open, the app
// checks in every 2 seconds (`emergencyKeepOpen`); after 2 minutes the daemon
// ends the session. When the check-ins stop (the page is left, the app closes),
// the daemon drops the stop.

import {
  api,
  type CurrentSession,
  type DaemonStatus,
  type EmergencyStatus,
  type PointsStatus,
  type SyncReport,
  type SyncStatus,
} from "$lib/api";
import { look } from "$lib/shop/look.svelte";

const FAST_MS = 1000;
const SLOW_MS = 5000;
const DAEMON_MS = 15_000;
/** Check in this often while the emergency stop is open (the daemon drops it after 10 s without). */
const KEEP_OPEN_MS = 2000;

class LiveSession {
  /** The running session, or null. */
  current = $state<CurrentSession | null>(null);
  /** The running session's id. `current` is new every second (it has the time you
   *  studied); this only changes when a session starts or ends, so use it to
   *  load something then. */
  sessionId = $derived(this.current?.session.id);
  /** "working" or "break"; undefined without a session. Also only when it changes. */
  phase = $derived(this.current?.state.phase);
  /** Your points and streak; null until they're read. */
  points = $state<PointsStatus | null>(null);
  /** The daemon's status; null when it isn't running. */
  daemon = $state<DaemonStatus | null>(null);
  /** False until the first answer about the daemon came in. */
  daemonChecked = $state(false);
  /** The clock, ticking every second for the countdowns. */
  now = $state(new Date());
  /** The last action that failed (a break without credit, the daemon gone). */
  error = $state<string | null>(null);
  /** True while an action waits for the daemon's answer. */
  busy = $state(false);
  /** The emergency stop while it's open, as the daemon last answered; else null. */
  emergency = $state<EmergencyStatus | null>(null);
  /** The emergency stop that just ended a session, for "Stopped · −50 points". */
  stoppedByEmergency = $state<EmergencyStatus | null>(null);
  /** Where the cloud sync stands; null when logged out. */
  cloud = $state<SyncStatus | null>(null);
  /** Goes up each time a sync brought rows from the cloud: reload what's shown. */
  cloudChanges = $state(0);
  /** True while "Sync now" waits for the daemon. */
  syncing = $state(false);
  #lastReceivedAt: string | null | undefined = undefined;
  /** The running session when the points were last read. Not $state: `follow`
   *  runs in an $effect, which would start over every time this is read. */
  #pointsFor: string | undefined;

  /** True from pressing "Emergency stop" until it's closed or done. */
  #holding = false;
  #keepOpenTimer: ReturnType<typeof setInterval> | undefined;

  #timer: ReturnType<typeof setTimeout> | undefined;
  #daemonTimer: ReturnType<typeof setInterval> | undefined;
  #clock: ReturnType<typeof setInterval> | undefined;
  #users = 0;

  /** Start following. Returns the function that stops again (for an $effect). */
  follow(): () => void {
    this.#users += 1;
    if (this.#users === 1) {
      this.#poll();
      this.refreshDaemon();
      this.#daemonTimer = setInterval(() => this.refreshDaemon(), DAEMON_MS);
      this.#clock = setInterval(() => (this.now = new Date()), 1000);
    }
    return () => {
      this.#users -= 1;
      if (this.#users > 0) return;
      clearTimeout(this.#timer);
      clearInterval(this.#daemonTimer);
      clearInterval(this.#clock);
    };
  }

  async #poll() {
    await this.refresh();
    this.#timer = setTimeout(() => this.#poll(), this.current ? FAST_MS : SLOW_MS);
  }

  async refresh() {
    try {
      this.current = await api.currentSession();
    } catch (e) {
      this.error = String(e);
    }
    // A session ended (or started): its points are in, show them at once.
    const id = this.current?.session.id;
    if (id === this.#pointsFor) return;
    const ended = this.#pointsFor;
    this.#pointsFor = id;
    const before = this.points?.balance ?? 0;
    await this.refreshPoints();
    // A session just paid out: the pet is happy too.
    if (ended && (this.points?.balance ?? 0) > before) look.cheer();
  }

  /** Read the points and the streak again; the old ones stay when it fails. */
  async refreshPoints() {
    try {
      this.points = await api.pointsStatus();
    } catch (e) {
      this.error = String(e);
    }
  }

  async refreshDaemon() {
    try {
      this.daemon = await api.daemonStatus();
    } catch {
      this.daemon = null;
    }
    this.daemonChecked = true;
    await this.refreshCloud();
    // Also after a sync from another computer, and when a new day begins.
    await this.refreshPoints();
  }

  /** Read the sync's status again (also right after logging in or out). */
  async refreshCloud() {
    try {
      this.cloud = await api.syncStatus();
    } catch {
      this.cloud = null;
    }
    const received = this.cloud?.lastReceivedAt ?? null;
    // Not on the first read: only rows that came in while the app was open.
    if (this.#lastReceivedAt !== undefined && received !== this.#lastReceivedAt) {
      this.cloudChanges += 1;
    }
    this.#lastReceivedAt = received;
  }

  /**
   * "Sync now", through the daemon. Returns the report, or the error: a
   * translation key ("sync.error.offline") or the daemon's text.
   */
  async syncNow(): Promise<{ report: SyncReport | null; error: string | null }> {
    this.syncing = true;
    try {
      const report = await api.syncNow();
      return { report, error: null };
    } catch (e) {
      return { report: null, error: String(e) };
    } finally {
      this.syncing = false;
      await this.refreshCloud();
    }
  }

  /** Seconds left until the running session ends. */
  get secondsLeft(): number {
    if (!this.current) return 0;
    return Math.max(0, (new Date(this.current.session.endAt).getTime() - this.now.getTime()) / 1000);
  }

  /** Seconds left of the current break. */
  get breakSecondsLeft(): number {
    const ends = this.current?.state.breakEndsAt;
    if (!ends) return 0;
    return Math.max(0, (new Date(ends).getTime() - this.now.getTime()) / 1000);
  }

  /** How far along the session is, 0 to 1. */
  get progress(): number {
    if (!this.current) return 0;
    const start = new Date(this.current.session.startAt).getTime();
    const end = new Date(this.current.session.endAt).getTime();
    return Math.min(1, Math.max(0, (this.now.getTime() - start) / (end - start)));
  }

  takeBreak = () => this.#ask(() => api.takeBreak());
  resume = () => this.#ask(() => api.resumeSession());

  /** "Emergency stop": open it in the daemon and keep checking in. */
  async openEmergency() {
    if (this.#holding) return;
    this.#holding = true;
    this.error = null;
    this.stoppedByEmergency = null;
    await this.#keepOpen();
    if (this.#holding) this.#keepOpenTimer = setInterval(() => this.#keepOpen(), KEEP_OPEN_MS);
  }

  /** "Keep studying", Escape or leaving the page: close the stop. */
  async cancelEmergency() {
    if (!this.#holding) return;
    this.#closeEmergency();
    try {
      await api.emergencyCancel();
    } catch {
      // The daemon is gone: then there's no stop left to close either.
    }
  }

  async #keepOpen() {
    try {
      const status = await api.emergencyKeepOpen();
      // Closed while this check-in was on its way: the cancel already went out.
      if (!this.#holding) return;
      if (status.stopped) {
        this.#closeEmergency();
        this.stoppedByEmergency = status;
        await this.refresh();
      } else {
        this.emergency = status;
      }
    } catch (e) {
      this.error = String(e);
      this.#closeEmergency();
      this.refreshDaemon();
    }
  }

  #closeEmergency() {
    this.#holding = false;
    clearInterval(this.#keepOpenTimer);
    this.emergency = null;
  }

  /** Ask the daemon for something, then show the new state at once. */
  async #ask(action: () => Promise<void>): Promise<boolean> {
    this.busy = true;
    this.error = null;
    try {
      await action();
      return true;
    } catch (e) {
      this.error = String(e);
      this.refreshDaemon();
      return false;
    } finally {
      await this.refresh();
      this.busy = false;
    }
  }
}

export const live = new LiveSession();

/** "1:10:24" or "4:58" */
export function clockText(seconds: number): string {
  const total = Math.max(0, Math.floor(seconds));
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor(total / 60) % 60;
  const rest = String(total % 60).padStart(2, "0");
  return hours > 0 ? `${hours}:${String(minutes).padStart(2, "0")}:${rest}` : `${minutes}:${rest}`;
}

/** "1:10" (hours and minutes) or "0:45", for "1:10 left" and "Elapsed 1:19". */
export function hoursText(seconds: number): string {
  const total = Math.max(0, Math.floor(seconds / 60));
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, "0")}`;
}
