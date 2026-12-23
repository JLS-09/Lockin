// Where everything goes in the week grid. Plain functions, no Svelte,
// so the component only has to draw what these return.
//
// The grid: one column for the hour labels, then one column per day.
// Row 1 holds the day headers; after that, one row per SLOT_MINUTES.
// A block from 10:15 to 12:15 simply spans the rows of that time.

import type { ClassBlock, StudySession } from "$lib/api";
import { addDays, isoDate } from "$lib/i18n/index.svelte";

/** Minutes per grid row. TimeEdit times are on 5-minute steps at the finest. */
export const SLOT_MINUTES = 5;

/** The hours shown when the week has no earlier or later classes, as in the mockups. */
const DEFAULT_FIRST_HOUR = 8;
const DEFAULT_LAST_HOUR = 19;

export interface DayColumn {
  date: Date;
  /** Grid column, counted from 1; column 1 holds the hour labels. */
  column: number;
  /** Its width compared to the other days: a day where classes overlap is wider. */
  width: number;
}

export interface PlacedBlock {
  block: ClassBlock;
  column: number;
  rowStart: number;
  rowEnd: number;
  /** Overlapping blocks sit side by side: this one is lane `lane` of `lanes`,
   *  and `span` lanes wide when the ones beside it are free. */
  lane: number;
  lanes: number;
  span: number;
}

/** A study session in the grid; it shares the lanes with the classes it overlaps. */
export interface PlacedSession {
  session: StudySession;
  column: number;
  rowStart: number;
  rowEnd: number;
  lane: number;
  lanes: number;
  span: number;
}

/** What the lanes need of a block or a session. */
interface Placed {
  rowStart: number;
  rowEnd: number;
  lane: number;
  lanes: number;
  span: number;
}

export interface WeekLayout {
  days: DayColumn[];
  firstHour: number;
  lastHour: number;
  /** Number of time rows (without the header row). */
  slots: number;
  blocks: PlacedBlock[];
  sessions: PlacedSession[];
}

function minutesOfDay(date: Date): number {
  return date.getHours() * 60 + date.getMinutes();
}

/** Grid row for a time of day; row 1 is the header. */
function rowFor(minutes: number, firstHour: number): number {
  return 2 + Math.round((minutes - firstHour * 60) / SLOT_MINUTES);
}

/**
 * Give overlapping blocks of one day their own lane.
 * Blocks that overlap (directly or through others) form a group; every block
 * takes the first lane that is free at its start, and all blocks of a group
 * share the group's number of lanes. A block with nothing beside it takes the
 * lanes on its right too.
 */
function assignLanes(blocks: Placed[]) {
  const sorted = [...blocks].sort((a, b) => a.rowStart - b.rowStart || b.rowEnd - a.rowEnd);
  let group: Placed[] = [];
  let laneEnds: number[] = []; // per lane: the row where its last block ends
  let groupEnd = 0;

  const closeGroup = () => {
    for (const placed of group) {
      placed.lanes = laneEnds.length;
      // Wider, up to the first lane with something at the same time.
      const right = group
        .filter((x) => x.lane > placed.lane && x.rowStart < placed.rowEnd && placed.rowStart < x.rowEnd)
        .map((x) => x.lane);
      placed.span = Math.min(laneEnds.length, ...right) - placed.lane;
    }
    group = [];
    laneEnds = [];
  };

  for (const placed of sorted) {
    if (placed.rowStart >= groupEnd) closeGroup();
    let lane = laneEnds.findIndex((end) => end <= placed.rowStart);
    if (lane === -1) {
      lane = laneEnds.length;
      laneEnds.push(0);
    }
    laneEnds[lane] = placed.rowEnd;
    placed.lane = lane;
    group.push(placed);
    groupEnd = Math.max(groupEnd, placed.rowEnd);
  }
  closeGroup();
}

/** A day with overlapping blocks gets more room, an empty one a bit less. */
function dayWidth(blocks: Placed[]): number {
  if (blocks.length === 0) return 0.7;
  const lanes = Math.max(...blocks.map((b) => b.lanes));
  return Math.min(1 + (lanes - 1) * 0.65, 2.3);
}

/** Lay out the week that starts on `monday`: its classes and its study sessions. */
export function layoutWeek(
  monday: Date,
  blocks: ClassBlock[],
  sessions: StudySession[] = [],
): WeekLayout {
  // The whole week: the weekend is for study sessions too.
  const days = Array.from({ length: 7 }, (_, i) => ({ date: addDays(monday, i), column: i + 2, width: 1 }));
  const timed = [...blocks, ...sessions];

  // Widen the hours to fit the earliest start and the latest end.
  let firstHour = DEFAULT_FIRST_HOUR;
  let lastHour = DEFAULT_LAST_HOUR;
  for (const block of timed) {
    const start = new Date(block.startAt);
    const end = new Date(block.endAt);
    firstHour = Math.min(firstHour, start.getHours());
    // An end at 00:00 the next day counts as 24:00.
    const endMinutes = isoDate(end) === isoDate(start) ? minutesOfDay(end) : 24 * 60;
    lastHour = Math.max(lastHour, Math.ceil(endMinutes / 60));
  }
  const slots = ((lastHour - firstHour) * 60) / SLOT_MINUTES;

  const columnByDay = new Map(days.map((d) => [isoDate(d.date), d.column]));
  // Column and rows of anything with a start and an end; null on a day not shown.
  const place = (item: { startAt: string; endAt: string }) => {
    const start = new Date(item.startAt);
    const end = new Date(item.endAt);
    const column = columnByDay.get(isoDate(start));
    if (column === undefined) return null;
    const endMinutes = isoDate(end) === isoDate(start) ? minutesOfDay(end) : 24 * 60;
    const rowStart = rowFor(minutesOfDay(start), firstHour);
    // At least one row high, so even a zero-length block stays visible.
    const rowEnd = Math.max(rowFor(endMinutes, firstHour), rowStart + 1);
    return { column, rowStart, rowEnd, lane: 0, lanes: 1, span: 1 };
  };

  const placed: PlacedBlock[] = [];
  for (const block of blocks) {
    const spot = place(block);
    if (spot) placed.push({ block, ...spot });
  }
  const placedSessions: PlacedSession[] = [];
  for (const session of sessions) {
    const spot = place(session);
    if (spot) placedSessions.push({ session, ...spot });
  }

  for (const day of days) {
    const own = [...placed, ...placedSessions].filter((p) => p.column === day.column);
    assignLanes(own);
    day.width = dayWidth(own);
  }

  return { days, firstHour, lastHour, slots, blocks: placed, sessions: placedSessions };
}

/** The grid row for a time on a given layout, e.g. for the "now" line. */
export function rowForTime(layout: WeekLayout, date: Date): number | null {
  const minutes = minutesOfDay(date);
  if (minutes < layout.firstHour * 60 || minutes >= layout.lastHour * 60) return null;
  return rowFor(minutes, layout.firstHour);
}

/** The column of `date`, if that day is shown. */
export function columnForDate(layout: WeekLayout, date: Date): number | null {
  return layout.days.find((d) => isoDate(d.date) === isoDate(date))?.column ?? null;
}

/** First day and last shown day, for the "9–13 Nov" range in the header. */
export function shownRange(layout: WeekLayout): [Date, Date] {
  return [layout.days[0].date, layout.days[layout.days.length - 1].date];
}


/** A free place in the grid for a new study session. */
export interface Spot {
  start: Date;
  end: Date;
  column: number;
  rowStart: number;
  rowEnd: number;
}

/** A click plans from a quarter past, half past, … */
const SPOT_STEP = 15;
/** … for two hours, as the dialog does, or until the next class or session. */
const SPOT_MINUTES = 120;

/**
 * Where a session goes when you point at `minutes` (after midnight) of a day;
 * null where there's no room: in the past, or on a class or a session.
 */
export function freeSpot(layout: WeekLayout, day: DayColumn, minutes: number, now: Date): Spot | null {
  const busy = [...layout.blocks.filter((b) => b.block.status !== "cancelled"), ...layout.sessions]
    .filter((b) => b.column === day.column)
    .map((b) => {
      const minutesOf = (row: number) => layout.firstHour * 60 + (row - 2) * SLOT_MINUTES;
      return { start: minutesOf(b.rowStart), end: minutesOf(b.rowEnd) };
    });
  if (busy.some((b) => b.start <= minutes && minutes < b.end)) return null;

  // Not in the class before: right after one that ends at 12:10, it starts at 12:10.
  const lastEnd = Math.max(0, ...busy.filter((b) => b.end <= minutes).map((b) => b.end));
  const start = Math.max(Math.floor(minutes / SPOT_STEP) * SPOT_STEP, lastEnd);
  const nextStart = Math.min(...busy.filter((b) => b.start > minutes).map((b) => b.start));
  const end = Math.min(start + SPOT_MINUTES, nextStart, 24 * 60 - 1);
  if (end - start < SPOT_STEP) return null;

  const at = (m: number) =>
    new Date(day.date.getFullYear(), day.date.getMonth(), day.date.getDate(), Math.floor(m / 60), m % 60);
  if (at(start) <= now) return null;
  return {
    start: at(start),
    end: at(end),
    column: day.column,
    rowStart: rowFor(start, layout.firstHour),
    // The grid ends at its last hour, also when the session goes on.
    rowEnd: Math.min(rowFor(end, layout.firstHour), layout.slots + 2),
  };
}
