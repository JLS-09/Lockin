<script lang="ts">
  // The week as a CSS Grid, following the week view mockup: hour labels on the
  // left, a column per day, class blocks placed by their start and end time.
  // Built from scratch, no calendar library: everything can be styled with tokens.
  // Deadlines (not in the mockups) sit under the day headers as small chips,
  // like all-day events in a calendar: most are due at 23:59, after the grid ends.
  // Study sessions are blocks with a lock, as in the mockup: planned ones with a
  // border, the running one pulsing with "Live" and the time left. Pointing at a
  // free place shows where a new session would go, a click there plans it.
  import type {
    Activity,
    BlockProfile,
    ClassBlock,
    Course,
    Deadline,
    FilterRule,
    StudySession,
  } from "$lib/api";
  import { hoursText, live } from "$lib/session/live.svelte";
  import { sessionAbout, sessionTimes } from "$lib/session/labels";
  import { isIgnored } from "$lib/api";
  import { formatDate, formatDay, formatTime, isoDate, t, tn } from "$lib/i18n/index.svelte";
  import { ignoringRule, kindLabel } from "$lib/week/labels";
  import {
    SLOT_MINUTES,
    columnForDate,
    freeSpot,
    rowForTime,
    type DayColumn,
    type PlacedBlock,
    type PlacedSession,
    type Spot,
    type WeekLayout,
  } from "$lib/week/layout";
  import { frameClass } from "$lib/shop/look.svelte";
  import { blockProgress } from "$lib/week/status";
  import StatusIcon from "./StatusIcon.svelte";

  let {
    layout,
    activities,
    courses,
    rules,
    now,
    selectedId,
    deadlines,
    onSelect,
    onShowAnyway,
    onOpenDeadline,
    onOpenSession,
    onPlan,
    border = "round",
    profiles = [],
  }: {
    layout: WeekLayout;
    activities: Activity[];
    courses: Map<string, Course>;
    rules: FilterRule[];
    /** The current time, updated by the page every minute. */
    now: Date;
    /** The block whose panel is open. */
    selectedId: string | null;
    /** Deadlines; the ones due on a shown day get a chip under its header. */
    deadlines: Deadline[];
    /** Click (or Enter / Space) on a block. */
    onSelect: (block: ClassBlock) => void;
    /** "Show anyway" on an ignored block. */
    onShowAnyway: (block: ClassBlock) => void;
    /** Click on a deadline chip. */
    onOpenDeadline: (deadline: Deadline) => void;
    /** Click on a study session. */
    onOpenSession: (session: StudySession) => void;
    /** Click on a free place: plan a session there. */
    onPlan: (spot: Spot) => void;
    /** The border around the blocks, from the shop. */
    border?: string;
    /** For the profile name on a session ("13:00–15:30 · Strict"). */
    profiles?: BlockProfile[];
  } = $props();

  const frame = $derived(frameClass(border));

  /** From an hour and a half there's room for a name on two lines. */
  function isTall(placed: { rowStart: number; rowEnd: number }): boolean {
    return (placed.rowEnd - placed.rowStart) * SLOT_MINUTES >= 90;
  }

  /** "13:00–15:30 · Strict", as in the mockup. */
  function sessionLine(session: StudySession): string {
    const profile = profiles.find((p) => p.id === session.profileId);
    return profile ? `${sessionTimes(session)} · ${profile.name}` : sessionTimes(session);
  }

  /** The session's status, with the running one taken from `live` (it may have started since loading). */
  function sessionStatus(session: StudySession): string {
    if (live.current?.session.id === session.id) return "running";
    return session.status;
  }

  // The deadlines of each shown day ("2026-11-16" → […]), sorted by due time.
  const deadlinesByDay = $derived.by(() => {
    const days = new Map(layout.days.map((d) => [isoDate(d.date), [] as Deadline[]]));
    for (const deadline of [...deadlines].sort((a, b) => a.dueAt.localeCompare(b.dueAt))) {
      days.get(isoDate(new Date(deadline.dueAt)))?.push(deadline);
    }
    return days;
  });

  // The header row grows with the busiest day, so every column lines up.
  const chipRows = $derived(Math.max(0, ...[...deadlinesByDay.values()].map((list) => list.length)));

  /** "late", "done", "cancelled" or "" for a chip's look. */
  function deadlineState(deadline: Deadline): string {
    if (deadline.status === "cancelled") return "cancelled";
    if (deadline.done) return "done";
    return new Date(deadline.dueAt) < now ? "late" : "";
  }

  /** "Lab report 2 · Databanken · due 23:59 · moved, was Mon 16 Nov" for the tooltip. */
  function deadlineTooltip(deadline: Deadline): string {
    const course = deadline.courseId ? courses.get(deadline.courseId)?.name : undefined;
    const due = t("week.deadlineDue", { time: formatTime(new Date(deadline.dueAt)) });
    const moved =
      deadline.status === "moved" && deadline.movedFrom
        ? t("urgent.movedFrom", { day: formatDay(new Date(deadline.movedFrom)) })
        : undefined;
    return [deadline.title, course, due, moved].filter(Boolean).join(" · ");
  }

  /** The time shows on the chip only when it isn't the usual 23:59. */
  function chipTime(deadline: Deadline): string | null {
    const due = new Date(deadline.dueAt);
    return due.getHours() === 23 && due.getMinutes() === 59 ? null : formatTime(due);
  }

  // Equal days, unless some overlap: those get wider, and the empty ones narrower.
  const crowded = $derived(layout.days.some((day) => day.width > 1));
  const widthOf = (day: DayColumn) => (crowded ? day.width : 1);
  const columns = $derived(layout.days.map((day) => `minmax(0, ${widthOf(day)}fr)`).join(" "));
  /** Narrower than this, the grid scrolls sideways. */
  const minWidth = $derived(52 + layout.days.reduce((sum, day) => sum + widthOf(day) * 90, 0));

  // The overlapping block under the mouse (or with the focus): a card beside it
  // shows all of its text, which doesn't fit in its lane.
  type Shown = { kind: "class"; placed: PlacedBlock } | { kind: "session"; placed: PlacedSession };
  let shown = $state<Shown | null>(null);

  function show(next: Shown) {
    shown = next.placed.lanes > 1 ? next : null;
  }

  /** A block's text as a tooltip, unless it has that card already. */
  function tip(placed: { lanes: number }, text: string): string | undefined {
    return placed.lanes > 1 ? undefined : text;
  }

  /** The card goes beside the day: to the right, or to the left for the last days. */
  function cardColumns(column: number): string {
    return column - 1 <= layout.days.length - 2 ? `${column + 1} / span 2` : `${column - 2} / span 2`;
  }

  const slotsPerHour = 60 / SLOT_MINUTES;
  const hours = $derived(
    Array.from({ length: layout.lastHour - layout.firstHour }, (_, i) => layout.firstHour + i),
  );
  const todayColumn = $derived(columnForDate(layout, now));
  const nowRow = $derived(todayColumn === null ? null : rowForTime(layout, now));

  function hourLabel(hour: number): string {
    return formatTime(new Date(2000, 0, 1, hour));
  }

  /** Blocks are buttons: Enter and Space open them too. */
  function onBlockKeydown(event: KeyboardEvent, block: ClassBlock) {
    if (event.target !== event.currentTarget) return; // e.g. "Show anyway" inside it
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      onSelect(block);
    }
  }

  // The free place under the mouse, shown as a preview of the new session.
  let spot = $state<Spot | null>(null);

  function followMouse(event: PointerEvent) {
    const found = spotAt(event);
    // Only when it's another place: the mouse moves far more often than that.
    if (found?.start.getTime() !== spot?.start.getTime()) spot = found;
  }

  /** The free place at the mouse; null on a block, the headers or the hours. */
  function spotAt(event: MouseEvent): Spot | null {
    const grid = event.currentTarget as HTMLElement;
    if ((event.target as Element).closest(".blk, .day, .hour")) return null;
    const headers = [...grid.querySelectorAll(".day")].map((x) => x.getBoundingClientRect());
    const index = headers.findIndex((x) => x.left <= event.clientX && event.clientX < x.right);
    if (index === -1) return null;
    const day = layout.days[index];
    const top = headers[index].bottom;
    const hourHeight = (grid.getBoundingClientRect().bottom - top) / hours.length;
    const minutes = (layout.firstHour + (event.clientY - top) / hourHeight) * 60;
    if (event.clientY < top) return null;
    return freeSpot(layout, day, minutes, new Date());
  }

  function planHere(event: MouseEvent) {
    const found = spotAt(event);
    if (found) onPlan(found);
  }

  /** "10:15–12:30" */
  function classTimes(block: ClassBlock): string {
    return `${formatTime(new Date(block.startAt))}–${formatTime(new Date(block.endAt))}`;
  }

  /** "Fri 13:00" */
  function dayAndTime(text: string): string {
    const date = new Date(text);
    return `${formatDate(date, { weekday: "short" })} ${formatTime(date)}`;
  }
</script>

<!-- "HOC · 13:30–15:00", in pieces that wrap or go away in a narrow lane. -->
{#snippet when(line: string, kind: string | null, placed: PlacedBlock)}
  {@const block = placed.block}
  <span class="line" title={tip(placed, line)}>
    {#if kind}<span class="kind">{kind}</span><span class="separator">{" · "}</span>{/if}<span class="times"
      >{formatTime(new Date(block.startAt))}<span class="end">–{formatTime(new Date(block.endAt))}</span></span
    >
  </span>
{/snippet}

<!-- For the mouse only: with the keyboard, N plans a session on any day and time. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div
  class="grid"
  class:has-spot={spot}
  onpointermove={followMouse}
  onpointerleave={() => (spot = null)}
  onclick={planHere}
  style:--chip-rows={chipRows}
  style:grid-template-columns="var(--hour-column) {columns}"
  style:min-width="{minWidth}px"
  style:grid-template-rows="var(--header-height) repeat({layout.slots}, calc(var(--hour-height) / {slotsPerHour}))"
>
  {#if todayColumn !== null}
    <div class="today" style:grid-column={todayColumn} style:grid-row="1 / -1"></div>
  {/if}

  {#each layout.days as day (day.column)}
    {@const isToday = day.column === todayColumn}
    {@const dayDeadlines = deadlinesByDay.get(isoDate(day.date)) ?? []}
    <div class="day" class:is-today={isToday} style:grid-column={day.column} style:grid-row="1">
      <div class="day-top">
        <span class="weekday">{formatDate(day.date, { weekday: "short" })}</span>
        {day.date.getDate()}
        {#if isToday}<span class="pill">{t("week.today")}</span>{/if}
      </div>
      {#each dayDeadlines as deadline (deadline.id)}
        {@const course = deadline.courseId ? courses.get(deadline.courseId) : undefined}
        {@const time = chipTime(deadline)}
        {@const state = deadlineState(deadline)}
        <button
          class="deadline {state}"
          style:--course={course?.color}
          title={deadlineTooltip(deadline)}
          onclick={() => onOpenDeadline(deadline)}
        >
          <svg class="icon" width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 21V4h11l-2 4 2 4H5" /></svg>
          {#if course}<span class="dot" aria-hidden="true"></span>{/if}
          {#if time}<span class="chip-time">{time}</span>{/if}
          <span class="ellipsis chip-title">{deadline.title}</span>
          {#if state === "done"}<span class="visually-hidden">{t("status.done")}</span>{/if}
          {#if state === "late"}<span class="visually-hidden">{t("status.behind")}</span>{/if}
        </button>
      {/each}
    </div>
  {/each}

  {#each hours as hour (hour)}
    <span class="hour" style:grid-row={2 + (hour - layout.firstHour) * slotsPerHour}>
      {hourLabel(hour)}
    </span>
  {/each}

  {#each layout.blocks as placed (placed.block.id)}
    {@const block = placed.block}
    {@const course = block.courseId ? courses.get(block.courseId) : undefined}
    {@const name = course?.name ?? block.title}
    {@const kind = kindLabel(block.kind)}
    {@const times = classTimes(block)}
    {@const selected = block.id === selectedId}
    {@const position = `grid-column: ${placed.column}; grid-row: ${placed.rowStart} / ${placed.rowEnd}; --lane: ${placed.lane}; --lanes: ${placed.lanes}; --span: ${placed.span}; --course: ${course?.color ?? "var(--text-faint)"}`}

    {#if isIgnored(block)}
      {@const rule = ignoringRule(block, rules)}
      {@const reason = rule
        ? t("block.ignoredByRule", { rule: rule.pattern })
        : block.ignoredOverride
          ? t("block.ignoredByHand")
          : t("block.ignored")}
      <div
        class="blk ignored"
        class:selected
        style={position}
        role="button"
        tabindex="0"
        aria-pressed={selected}
        onclick={() => onSelect(block)}
        onpointerenter={() => show({ kind: "class", placed })}
        onpointerleave={() => (shown = null)}
        onfocus={() => show({ kind: "class", placed })}
        onblur={() => (shown = null)}
        onkeydown={(e) => onBlockKeydown(e, block)}
      >
        <div class="blk-title">
          <span class="ellipsis" title={tip(placed, name)}>{name}</span>
          <svg class="icon" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M3 3l18 18M10.6 6.1A9 9 0 0 1 21 12a10 10 0 0 1-2.3 3M6.6 6.6A10 10 0 0 0 3 12c2 4 5.5 6 9 6 1.6 0 3.1-.4 4.4-1.1" /></svg>
        </div>
        <span title={tip(placed, times)}>{times}</span>
        <span title={tip(placed, reason)}>{reason}</span>
        <button
          class="btn btn-small"
          onclick={(e) => {
            e.stopPropagation(); // not also open the block
            onShowAnyway(block);
          }}
        >
          {t("block.showAnyway")}
        </button>
      </div>
    {:else if block.status === "cancelled"}
      {@const line = kind ? `${kind} · ${times}` : times}
      <div
        class="blk cancelled {frame}"
        class:tall={isTall(placed)}
        class:selected
        style={position}
        role="button"
        tabindex="0"
        aria-pressed={selected}
        onclick={() => onSelect(block)}
        onpointerenter={() => show({ kind: "class", placed })}
        onpointerleave={() => (shown = null)}
        onfocus={() => show({ kind: "class", placed })}
        onblur={() => (shown = null)}
        onkeydown={(e) => onBlockKeydown(e, block)}
      >
        <div class="blk-title">
          <span class="name"><span class="dot" aria-hidden="true"></span><s class="ellipsis" title={tip(placed, name)}>{name}</s></span>
          <span class="cancelled-label">{t("block.cancelled")}</span>
        </div>
        {@render when(line, kind, placed)}
      </div>
    {:else}
      {@const progress = blockProgress(block, activities, now)}
      {@const showCount = progress.status === "partial" || progress.status === "behind"}
      {@const line = kind ? `${kind} · ${times}` : times}
      {@const count = tn("block.activities", progress.total, { done: progress.done, total: progress.total })}
      {@const movedText = block.movedFrom
        ? t("block.movedFrom", { from: dayAndTime(block.movedFrom) })
        : t("block.moved")}
      <div
        class="blk {frame}"
        class:tall={isTall(placed)}
        class:selected
        style={position}
        role="button"
        tabindex="0"
        aria-pressed={selected}
        onclick={() => onSelect(block)}
        onpointerenter={() => show({ kind: "class", placed })}
        onpointerleave={() => (shown = null)}
        onfocus={() => show({ kind: "class", placed })}
        onblur={() => (shown = null)}
        onkeydown={(e) => onBlockKeydown(e, block)}
      >
        <div class="blk-title">
          <span class="name"><span class="dot" aria-hidden="true"></span><span class="ellipsis" title={tip(placed, name)}>{name}</span></span>
          {#if progress.status}<StatusIcon status={progress.status} />{/if}
        </div>
        {@render when(line, kind, placed)}
        {#if showCount}
          <span title={tip(placed, count)}>{count}</span>
        {:else if block.location}
          <span class="place" title={tip(placed, block.location)}>{block.location}</span>
        {/if}
        {#if block.status === "moved"}
          <span class="moved" title={tip(placed, movedText)}>
            <svg class="icon" width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" aria-hidden="true"><path d="M5 12h14M13 6l6 6-6 6" /></svg>
            <span class="ellipsis">{movedText}</span>
          </span>
        {/if}
      </div>
    {/if}
  {/each}

  {#each layout.sessions as placed (placed.session.id)}
    {@const session = placed.session}
    {@const status = sessionStatus(session)}
    {@const times = sessionLine(session)}
    {@const about = sessionAbout(session, courses)}
    {@const position = `grid-column: ${placed.column}; grid-row: ${placed.rowStart} / ${placed.rowEnd}; --lane: ${placed.lane}; --lanes: ${placed.lanes}; --span: ${placed.span}`}
    <div
      class="blk session {status} {frame}"
      class:tall={isTall(placed)}
      style={position}
      role="button"
      tabindex="0"
      onclick={() => onOpenSession(session)}
      onpointerenter={() => show({ kind: "session", placed })}
      onpointerleave={() => (shown = null)}
      onfocus={() => show({ kind: "session", placed })}
      onblur={() => (shown = null)}
      onkeydown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          onOpenSession(session);
        }
      }}
    >
      <div class="blk-title">
        <span class="name">
          <svg class="icon lock" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" aria-hidden="true"><rect x="5" y="11" width="14" height="10" rx="2" /><path d="M8 11V8a4 4 0 0 1 8 0v3" /></svg>
          <span class="ellipsis">{t("session.untitled")}</span>
        </span>
        {#if status === "running"}
          <span class="live-label">{t("session.live")}</span>
        {:else if status === "done"}
          <StatusIcon status="done" />
        {:else if status === "stopped"}
          <StatusIcon status="behind" label={t("session.status.stopped")} />
        {:else if status === "missed"}
          <span class="missed-label">{t("session.status.missed")}</span>
        {:else}
          <StatusIcon status="planned" />
        {/if}
      </div>
      <span class="session-times" title={tip(placed, times)}>{times}</span>
      {#if about}<span title={tip(placed, about)}>{about}</span>{/if}
      {#if status === "running"}
        <span>{t("live.left", { time: hoursText(live.secondsLeft + 59) })}</span>
      {/if}
    </div>
  {/each}

  {#if shown}
    {@const { rowStart, rowEnd, column } = shown.placed}
    {@const late = rowStart > layout.slots * 0.75}
    <div
      class="details"
      class:left={column - 1 > layout.days.length - 2}
      class:late
      style="grid-column: {cardColumns(column)}; grid-row: {late ? `2 / ${rowEnd}` : `${rowStart} / -1`}"
      aria-hidden="true"
    >
      {#if shown.kind === "class"}
        {@const block = shown.placed.block}
        {@const course = block.courseId ? courses.get(block.courseId) : undefined}
        {@const progress = blockProgress(block, activities, now)}
        <span class="details-title" style:--course={course?.color ?? "var(--text-faint)"}>
          <span class="dot"></span>{course?.name ?? block.title}
        </span>
        <span>{[kindLabel(block.kind), classTimes(block)].filter(Boolean).join(" · ")}</span>
        {#if block.location}<span>{block.location}</span>{/if}
        {#if block.status === "cancelled"}<span class="cancelled-label">{t("block.cancelled")}</span>{/if}
        {#if block.status === "moved" && block.movedFrom}
          <span>{t("block.movedFrom", { from: dayAndTime(block.movedFrom) })}</span>
        {/if}
        {#if progress.total > 0}
          <span>{tn("block.activities", progress.total, { done: progress.done, total: progress.total })}</span>
        {/if}
      {:else}
        {@const session = shown.placed.session}
        {@const about = sessionAbout(session, courses)}
        <span class="details-title">{t("session.untitled")}</span>
        <span>{sessionLine(session)}</span>
        {#if about}<span>{about}</span>{/if}
      {/if}
    </div>
  {/if}

  {#if spot}
    <div
      class="blk session spot {frame}"
      class:tall={isTall(spot)}
      style="grid-column: {spot.column}; grid-row: {spot.rowStart} / {spot.rowEnd}; --lane: 0; --lanes: 1; --span: 1"
      aria-hidden="true"
    >
      <div class="blk-title">
        <span class="name">
          <svg class="icon" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round"><path d="M12 5v14M5 12h14" /></svg>
          <span class="ellipsis">{t("session.untitled")}</span>
        </span>
      </div>
      <span class="session-times">{formatTime(spot.start)}–{formatTime(spot.end)}</span>
    </div>
  {/if}

  {#if todayColumn !== null && nowRow !== null}
    <div class="now" style:grid-column={todayColumn} style:grid-row={nowRow} aria-hidden="true"></div>
  {/if}
</div>

<style>
  .grid {
    /* Seven days (the mockup has five). Sizes from the mockup: 52 px per hour, a 40 px header row,
       plus a row of chips per deadline on the busiest day. */
    --hour-column: 52px;
    --header-height: calc(40px + var(--chip-rows) * 26px);
    --hour-height: 52px;

    display: grid;
    /* A line every hour, starting under the header row. */
    background-image: repeating-linear-gradient(
      to bottom,
      var(--grid-line) 0 1px,
      transparent 1px var(--hour-height)
    );
    background-position: 0 var(--header-height);
    background-repeat: repeat-x;
    background-size: 100% 100%;
  }

  .today {
    background: var(--today-column);
    border-radius: var(--radius);
  }

  .day {
    display: flex;
    flex-direction: column;
    min-width: 0;
    padding: 0 var(--space-1) var(--space-1);
    font-size: var(--text-base);
    color: var(--text-muted);
  }

  .day-top {
    height: 40px;
    flex: none;
    display: flex;
    align-items: center;
    gap: 5px;
    padding: 0 0 0 6px;
  }

  /* A deadline chip: flag, course dot, time (if not 23:59) and title. */
  .deadline {
    height: 22px;
    margin-bottom: 4px;
    flex: none;
    display: flex;
    align-items: center;
    gap: 5px;
    min-width: 0;
    padding: 0 6px;
    border: 0;
    border-radius: var(--radius-sm);
    background: var(--tag);
    color: var(--text);
    font-size: var(--text-sm);
    text-align: left;
    cursor: pointer;
    position: relative;
    z-index: 1;
    transition: background-color var(--duration-micro) var(--ease-out);
  }

  .deadline:hover {
    background: var(--surface-active);
  }

  .deadline .dot {
    background: var(--course);
  }

  .chip-time {
    flex: none;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }

  .chip-title {
    flex: 1;
  }

  /* Late: red flag and text, as "behind" everywhere. */
  .deadline.late {
    color: var(--status-behind-text);
  }

  /* Done: faded and struck through; cancelled: struck through. */
  .deadline.done,
  .deadline.cancelled {
    color: var(--text-done);
  }

  .deadline.done .chip-title,
  .deadline.cancelled .chip-title {
    text-decoration: line-through;
  }

  .weekday {
    font-weight: var(--weight-bold);
    color: var(--text);
    text-transform: capitalize;
  }

  .is-today {
    color: var(--text);
  }

  .is-today .weekday {
    font-weight: var(--weight-heavy);
  }

  .pill {
    margin-left: auto;
    font-size: var(--text-sm);
    padding: 2px 7px;
    border-radius: 99px;
    background: var(--pill);
  }

  .hour {
    grid-column: 1;
    margin-top: -7px;
    padding-left: 6px;
    font-size: var(--text-sm);
    color: var(--text-faint);
    font-variant-numeric: tabular-nums;
  }

  .blk {
    container-type: inline-size;
    /* Overlapping blocks share the day column: each gets 1/lanes of it. */
    width: calc((100% - 8px) * var(--span) / var(--lanes) - 2px);
    margin: 2px 4px 2px calc(4px + (100% - 8px) * var(--lane) / var(--lanes));
    padding: 6px 8px;
    border-radius: var(--radius);
    --fill: color-mix(in srgb, var(--course) var(--course-tint), var(--bg));
    --edge: color-mix(in srgb, var(--course) 55%, var(--bg));
    background: var(--fill);
    display: flex;
    flex-direction: column;
    gap: 2px;
    overflow: hidden;
    position: relative;
    z-index: 1;
    font-size: var(--text-sm);
    color: var(--text-muted);
    transition: transform var(--duration-micro) var(--ease-out);
  }

  .blk {
    cursor: pointer;
  }

  .blk:hover {
    transform: translateY(-1px);
  }

  /* The block whose panel is open. */
  .blk.selected {
    --edge: var(--control);
    outline: 2px solid var(--control);
    outline-offset: -1px;
  }

  /* Lines keep their height: a short block cuts off the last ones instead of squashing them. */
  .blk > span {
    flex: none;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .blk-title {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 4px;
    font-size: var(--text-base);
    font-weight: var(--weight-bold);
    color: var(--text);
  }

  .name {
    display: flex;
    align-items: center;
    gap: 5px;
    min-width: 0;
  }

  /* Long course names end in "…" instead of being cut off. */
  .ellipsis {
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  /* In a narrow lane the text gets the room: no dot (the block has the color
     already), and the kind and the times can take two lines instead of being cut off. */
  @container (max-width: 110px) {
    .name .dot,
    .name .lock {
      display: none;
    }

    .blk > .line {
      white-space: normal;
    }

    .line .separator {
      display: none;
    }

    .kind,
    .times {
      display: inline-block;
      white-space: nowrap;
    }

    .kind {
      margin-right: 4px;
    }
  }

  /* Narrower still: only when it starts (the block shows how long it takes), and
     more lines for the name. The room is on the card beside it. */
  @container (max-width: 66px) {
    .line .end,
    .place {
      display: none;
    }

    .tall .name .ellipsis {
      -webkit-line-clamp: 3;
      line-clamp: 3;
    }
  }

  /* All of an overlapping block's text, beside its day. */
  .details {
    align-self: start;
    justify-self: start;
    z-index: 4;
    width: max-content;
    max-width: 260px;
    margin: 2px 6px;
    padding: 10px 12px;
    border: 1px solid var(--border-dashed);
    border-radius: var(--radius);
    background: var(--surface-2);
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: var(--text-sm);
    color: var(--text-muted);
    pointer-events: none;
  }

  /* Near the end of the day it grows upwards. */
  .details.late {
    align-self: end;
  }

  .details.left {
    justify-self: end;
  }

  .details-title {
    display: flex;
    align-items: baseline;
    gap: 6px;
    font-size: var(--text-base);
    font-weight: var(--weight-bold);
    color: var(--text);
  }

  .tall .blk-title {
    align-items: flex-start;
  }

  .tall .name {
    align-items: baseline;
  }

  .tall .name .ellipsis {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    white-space: normal;
    overflow-wrap: anywhere;
  }

  .icon {
    flex: none;
  }

  .dot {
    width: 8px;
    height: 8px;
    border-radius: 2px;
    flex: none;
    background: var(--course);
  }

  .moved {
    align-self: flex-start;
    max-width: 100%;
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    margin-top: 2px;
    padding: 1px 6px;
    border-radius: var(--radius-sm);
    background: var(--tag);
    color: var(--text);
  }

  .cancelled {
    --fill: var(--cancelled-surface);
    --edge: var(--border-strong);
    border: 1px solid var(--edge);
  }

  .cancelled .name {
    color: var(--text-muted);
  }

  .cancelled-label {
    flex: none;
    font-size: var(--text-sm);
    font-weight: var(--weight-bold);
    color: var(--text-cancelled);
  }

  .ignored {
    --fill: transparent;
    border: 1px dashed var(--border-dashed);
    color: var(--text-faint);
  }

  .ignored .blk-title {
    color: var(--text-ignored);
    font-weight: var(--weight-medium);
  }

  .btn-small {
    white-space: nowrap;
    margin-top: 6px;
    align-self: flex-start;
    min-height: 28px;
    padding: 0 10px;
    font-size: var(--text-sm);
  }

  /* Study sessions: grey with a lock, no course tint (the course is in the text). */
  .session {
    --fill: var(--session-surface);
    --edge: var(--session-border);
  }

  .session .lock {
    color: var(--control);
  }

  .session.planned {
    border: 1px solid var(--edge);
  }

  .session.running {
    --fill: var(--session-live-surface);
  }

  /* Where a click plans a session. It lets the mouse through to the grid. */
  .grid.has-spot {
    cursor: pointer;
  }

  .spot {
    border: 1px dashed var(--control);
    opacity: 0.85;
    pointer-events: none;
  }

  .blk.spot .session-times {
    white-space: normal;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }

  .session.running .session-times {
    color: var(--text);
  }

  /* The running session pulses, as "study session active" does everywhere. */
  .session.running::after {
    content: "";
    position: absolute;
    inset: 0;
    border-radius: var(--radius);
    border: 1.5px solid var(--status-active);
    animation: var(--pulse);
    pointer-events: none;
  }

  .live-label {
    flex: none;
    font-size: var(--text-sm);
    font-weight: var(--weight-medium);
    color: var(--text);
  }

  /* Missed costs nothing: a quiet grey label, not a red one. */
  .session.missed {
    color: var(--text-faint);
  }

  .missed-label {
    flex: none;
    font-size: var(--text-sm);
    font-weight: var(--weight-medium);
    color: var(--text-muted);
  }

  .now {
    align-self: start;
    height: 2px;
    background: var(--text);
    border-radius: 1px;
    position: relative;
    z-index: 2;
    pointer-events: none;
  }

  .now::before {
    content: "";
    position: absolute;
    left: -4px;
    top: -3px;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--text);
  }
</style>
