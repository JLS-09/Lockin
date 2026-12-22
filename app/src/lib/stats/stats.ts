// The Statistics page's calculations: which weeks it shows, adding weeks up,
// and the chart's scale. Plain functions, no Svelte. The numbers per week come
// from Rust (stats.rs).

import type { CourseTime, WeekClasses, WeekStats } from "$lib/api";
import { addDays, isoDate, parseIsoDate, t } from "$lib/i18n/index.svelte";
import { findSemesters, semesterEnd } from "$lib/week/semester";

/** "2026-12-21", the Monday of a day's week. */
export function mondayOf(date: Date): string {
  return isoDate(addDays(date, -((date.getDay() + 6) % 7)));
}

/**
 * The first week of the semester `now` is in: W1, the same as on the Semester
 * page (its first week with classes). Without classes yet, this week. The weeks
 * run on after the last class, because the exam weeks are study weeks too.
 */
export function firstWeek(classWeeks: WeekClasses[], now: Date): string {
  const today = mondayOf(now);
  const end = semesterEnd(now).getTime();
  const semester = findSemesters(classWeeks).find(
    (s) => semesterEnd(addDays(parseIsoDate(s.weeks[0]), 3)).getTime() === end,
  );
  return semester && semester.weeks[0] <= today ? semester.weeks[0] : today;
}

/** All these weeks as one: the totals, and the time per course. */
export function sum(weeks: WeekStats[]): Omit<WeekStats, "week"> {
  const total = {
    plannedSeconds: 0,
    studiedSeconds: 0,
    breakTakenSeconds: 0,
    breakEarnedSeconds: 0,
    emergencyStops: 0,
    missed: 0,
    activitiesDone: 0,
    activitiesTotal: 0,
    points: 0,
  };
  const courses = new Map<string | null, CourseTime>();
  for (const week of weeks) {
    for (const key of Object.keys(total) as (keyof typeof total)[]) total[key] += week[key];
    for (const item of week.courses) {
      const course = courses.get(item.courseId);
      courses.set(item.courseId, {
        courseId: item.courseId,
        plannedSeconds: (course?.plannedSeconds ?? 0) + item.plannedSeconds,
        studiedSeconds: (course?.studiedSeconds ?? 0) + item.studiedSeconds,
      });
    }
  }
  // Most planned first, as in the mockup.
  const sorted = [...courses.values()].sort((a, b) => b.plannedSeconds - a.plannedSeconds);
  return { ...total, courses: sorted };
}

/** "6h 40m", "9h" or "35m", in whole minutes. */
export function duration(seconds: number): string {
  const total = Math.round(seconds / 60);
  const hours = Math.floor(total / 60);
  const minutes = total % 60;
  if (hours === 0) return t("stats.minutes", { minutes });
  if (minutes === 0) return t("stats.hours", { hours });
  return t("stats.hoursMinutes", { hours, minutes: String(minutes).padStart(2, "0") });
}

/** A whole percentage, or 0 when there's nothing to divide by. */
export function percent(part: number, whole: number): number {
  return whole > 0 ? Math.round((100 * part) / whole) : 0;
}

/** The top of the chart in whole hours: an even number, so its half is whole too. */
export function chartHours(weeks: WeekStats[]): number {
  const most = Math.max(0, ...weeks.map((w) => Math.max(w.plannedSeconds, w.studiedSeconds)));
  return Math.max(2, Math.ceil(most / 7200) * 2);
}
