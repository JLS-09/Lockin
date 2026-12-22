<script lang="ts">
  // The Statistics page, following its mockup: five tiles, the study time per
  // course (planned behind, really studied in the course's color) and the hours
  // per week as a chart or a table. "This week" and "Semester" change the tiles
  // and the courses; the weeks always show the whole semester so far.
  // The table also has the points per week (not in the mockup).
  // Rust works out every week (stats.rs), this page adds them up.
  import { untrack } from "svelte";
  import { api, type Course, type CourseTime, type WeekStats } from "$lib/api";
  import { formatNumber, t, tn } from "$lib/i18n/index.svelte";
  import { live } from "$lib/session/live.svelte";
  import { chartHours, duration, firstWeek, mondayOf, percent, sum } from "$lib/stats/stats";

  /** Read again this often while a session runs, so "Studied" keeps up. */
  const REFRESH_MS = 60_000;

  let weeks = $state<WeekStats[]>([]);
  let courses = $state(new Map<string, Course>());
  let error = $state<string | null>(null);
  let loaded = $state(false);

  let range = $state<"week" | "semester">("week");
  let showTable = $state(false);
  /** The course and the week the mouse was on last, for the line under each chart. */
  let hoveredCourse = $state<string | null | undefined>(undefined);
  let hoveredWeek = $state<string | null>(null);

  async function load() {
    try {
      const now = new Date();
      const [list, classWeeks] = await Promise.all([api.courses(), api.classWeeks()]);
      weeks = await api.weekStats(firstWeek(classWeeks, now), mondayOf(now));
      courses = new Map(list.map((c) => [c.id, c]));
      error = null;
      loaded = true;
    } catch (e) {
      error = String(e);
    }
  }

  // At first, when a session starts or ends, and when the cloud sync brought
  // changes from another computer.
  $effect(() => {
    void live.current?.session.id;
    void live.cloudChanges;
    untrack(() => load());
  });

  $effect(() => {
    const timer = setInterval(() => {
      if (live.current) load();
    }, REFRESH_MS);
    return () => clearInterval(timer);
  });

  // The last week is this one.
  const current = $derived(weeks.at(-1));
  const total = $derived(sum(range === "week" ? weeks.slice(-1) : weeks));
  const streak = $derived(live.points?.streak);

  // ---------- Per course ----------

  const longest = $derived(
    Math.max(1, ...total.courses.map((c) => Math.max(c.plannedSeconds, c.studiedSeconds))),
  );

  function courseName(item: CourseTime): string {
    return (item.courseId && courses.get(item.courseId)?.name) || t("stats.noCourse");
  }

  function courseColor(item: CourseTime): string {
    return (item.courseId && courses.get(item.courseId)?.color) || "var(--chart-bar)";
  }

  function courseTip(item: CourseTime): string {
    return t("stats.courseTip", {
      name: courseName(item),
      studied: duration(item.studiedSeconds),
      planned: duration(item.plannedSeconds),
    });
  }

  const courseLine = $derived.by(() => {
    const item = total.courses.find((c) => c.courseId === hoveredCourse);
    return item ? courseTip(item) : t("stats.hoverCourse");
  });

  // ---------- Per week ----------

  const topHours = $derived(chartHours(weeks));
  /** With many weeks only every other label fits; this week always has one. */
  const labelStep = $derived(weeks.length > 14 ? 2 : 1);

  /** The share of the chart's height, 0 to 100. */
  const height = (seconds: number) => (100 * seconds) / (topHours * 3600);

  function weekTip(item: WeekStats, index: number): string {
    return t(item === current ? "stats.weekTipCurrent" : "stats.weekTip", {
      number: index + 1,
      studied: duration(item.studiedSeconds),
      planned: duration(item.plannedSeconds),
    });
  }

  const weekLine = $derived.by(() => {
    const found = weeks.findIndex((w) => w.week === hoveredWeek);
    const index = found >= 0 ? found : weeks.length - 1;
    return weeks[index] ? weekTip(weeks[index], index) : "";
  });
</script>

<div class="page">
  <header>
    <div class="title">
      <h1>{t("nav.stats")}</h1>
      <span class="sub">{t("stats.subtitle")}</span>
    </div>
    <div class="range" role="group" aria-label={t("stats.range")}>
      <button class="btn btn-small" aria-pressed={range === "week"} onclick={() => (range = "week")}>{t("stats.week")}</button>
      <button class="btn btn-small" aria-pressed={range === "semester"} onclick={() => (range = "semester")}>{t("stats.semester")}</button>
    </div>
  </header>

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if loaded}
    <div class="tiles">
      <div class="card tile">
        <span class="small">{t(range === "week" ? "stats.studiedWeek" : "stats.studiedSemester")}</span>
        <span class="number">{duration(total.studiedSeconds)}</span>
        <span class="small">
          {total.plannedSeconds > 0
            ? t("stats.ofPlanned", {
                time: duration(total.plannedSeconds),
                percent: percent(total.studiedSeconds, total.plannedSeconds),
              })
            : t("stats.nothingPlanned")}
        </span>
      </div>
      <div class="card tile">
        <span class="small">{t("stats.activities")}</span>
        <span class="number">{total.activitiesTotal > 0 ? `${percent(total.activitiesDone, total.activitiesTotal)}%` : "–"}</span>
        <span class="small">
          {total.activitiesTotal > 0
            ? t(range === "week" ? "stats.activitiesWeek" : "stats.activitiesSemester", {
                done: total.activitiesDone,
                total: total.activitiesTotal,
              })
            : t("stats.noActivities")}
        </span>
      </div>
      <div class="card tile">
        <span class="small">{t("stats.breaks")}</span>
        <span class="number">{duration(total.breakTakenSeconds)}</span>
        <span class="small">{t("stats.breaksEarned", { time: duration(total.breakEarnedSeconds) })}</span>
      </div>
      <div class="card tile">
        <span class="small">{t("stats.stops")}</span>
        <span class="number">{total.emergencyStops}</span>
        <span class="small">{tn("stats.missed", total.missed)}</span>
      </div>
      <div class="card tile">
        <span class="small">{t("stats.streak")}</span>
        <span class="number">{tn("stats.days", streak?.days ?? 0)}</span>
        <span class="small">{tn("stats.best", streak?.best ?? 0)}</span>
      </div>
    </div>

    <div class="charts">
      <section class="card chart" aria-labelledby="courses-heading">
        <div class="head">
          <h2 id="courses-heading">{t("stats.perCourse")}</h2>
          <div class="legend" aria-hidden="true">
            <span>
              <span class="mix">
                {#each total.courses.slice(0, 3) as item (item.courseId)}<span style:background={courseColor(item)}></span>{/each}
              </span>
              {t("stats.actual")}
            </span>
            <span><span class="plan-swatch"></span>{t("stats.planned")}</span>
          </div>
        </div>
        {#if total.courses.length === 0}
          <p class="empty">{t(range === "week" ? "stats.noSessionsWeek" : "stats.noSessionsSemester")}</p>
        {:else}
          <ul>
            {#each total.courses as item (item.courseId)}
              <!-- Hovering only repeats the row's own numbers in the line below. -->
              <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
              <li onmouseenter={() => (hoveredCourse = item.courseId)}>
                <span class="name">
                  <span class="dot" style:background={courseColor(item)}></span>
                  <span class="ellipsis" title={courseName(item)}>{courseName(item)}</span>
                </span>
                <span class="track" title={courseTip(item)}>
                  <span class="plan" style:width="{(100 * item.plannedSeconds) / longest}%"></span>
                  <span class="actual" style:width="{(100 * item.studiedSeconds) / longest}%" style:background={courseColor(item)}></span>
                </span>
                <span class="times"><span class="strong">{duration(item.studiedSeconds)}</span> / {duration(item.plannedSeconds)}</span>
              </li>
            {/each}
          </ul>
          <p class="line">{courseLine}</p>
        {/if}
      </section>

      <section class="card chart" aria-labelledby="weeks-heading">
        <div class="head">
          <h2 id="weeks-heading">{t("stats.perWeek")}</h2>
          <button class="btn btn-small" onclick={() => (showTable = !showTable)}>
            {t(showTable ? "stats.showChart" : "stats.showTable")}
          </button>
        </div>
        {#if showTable}
          <div class="table">
            <table>
              <thead>
                <tr>
                  <th scope="col">{t("stats.weekColumn")}</th>
                  <th scope="col">{t("stats.studied")}</th>
                  <th scope="col">{t("stats.planned")}</th>
                  <th scope="col">{t("stats.points")}</th>
                </tr>
              </thead>
              <tbody>
                {#each weeks as item, i (item.week)}
                  <tr>
                    <td>{t("stats.weekShort", { number: i + 1 })}</td>
                    <td>
                      {item === current
                        ? t("stats.soFar", { time: duration(item.studiedSeconds) })
                        : duration(item.studiedSeconds)}
                    </td>
                    <td>{duration(item.plannedSeconds)}</td>
                    <td>{item.points > 0 ? "+" : ""}{formatNumber(item.points)}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {:else}
          <div class="plot" role="img" aria-label="{t('stats.perWeek')}. {weekLine}">
            <div class="axis">
              <span>{t("stats.hours", { hours: topHours })}</span>
              <span>{t("stats.hours", { hours: topHours / 2 })}</span>
              <span>0</span>
            </div>
            <div class="weeks">
              <div class="bars">
                {#each weeks as item, i (item.week)}
                  <!-- svelte-ignore a11y_no_static_element_interactions -->
                  <div class="column" title={weekTip(item, i)} onmouseenter={() => (hoveredWeek = item.week)}>
                    {#if item.plannedSeconds > 0}
                      <div class="plan-line" style:bottom="{height(item.plannedSeconds)}%"></div>
                    {/if}
                    <div class="bar" class:current={item === current} style:height="{height(item.studiedSeconds)}%"></div>
                  </div>
                {/each}
              </div>
              <div class="labels">
                {#each weeks as item, i (item.week)}
                  <span>{(weeks.length - 1 - i) % labelStep === 0 ? t("stats.weekShort", { number: i + 1 }) : ""}</span>
                {/each}
              </div>
            </div>
          </div>
          <div class="foot">
            <span class="legend" aria-hidden="true">
              <span><span class="bar-swatch"></span>{t("stats.studied")}</span>
              <span><span class="line-swatch"></span>{t("stats.planned")}</span>
            </span>
            <span class="strong">{weekLine}</span>
          </div>
        {/if}
      </section>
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
    align-items: baseline;
    gap: var(--space-3);
  }

  h1 {
    font-size: var(--text-lg);
    font-weight: var(--weight-heavy);
    letter-spacing: -0.01em;
  }

  h2 {
    font-size: var(--text-title);
    font-weight: var(--weight-bold);
  }

  .sub {
    font-size: var(--text-md);
    color: var(--text-muted);
  }

  .range {
    display: flex;
    gap: var(--space-1);
  }

  .btn-small {
    min-height: 32px;
    font-size: var(--text-base);
  }

  .btn-small[aria-pressed="true"] {
    background: var(--surface-active);
  }

  .card {
    background: var(--surface-1);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
  }

  .tiles {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3);
  }

  .tile {
    flex: 1 1 180px;
    min-width: 0;
    padding: var(--space-4) 18px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .number {
    font-size: var(--text-xl);
    font-weight: var(--weight-bold);
    font-variant-numeric: tabular-nums;
  }

  .small {
    font-size: var(--text-sm);
    color: var(--text-muted);
  }

  .charts {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-4);
    align-items: stretch;
  }

  .chart {
    flex: 1 1 460px;
    min-width: 0;
    padding: 18px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    min-height: 32px;
  }

  .legend {
    display: flex;
    gap: 14px;
    font-size: var(--text-sm);
    color: var(--text-muted);
  }

  .legend > span {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .mix {
    display: flex;
    gap: 1px;
    border-radius: 2px;
    overflow: hidden;
  }

  .mix span {
    width: 5px;
    height: 8px;
  }

  .plan-swatch {
    width: 14px;
    height: 8px;
    border: 1px solid var(--chart-plan-border);
    border-radius: 2px;
    background: var(--chart-plan);
  }

  .bar-swatch {
    width: 10px;
    height: 10px;
    border-radius: 2px;
    background: var(--chart-bar);
  }

  .line-swatch {
    width: 14px;
    height: 2px;
    background: var(--chart-plan-line);
  }

  .empty {
    color: var(--text-muted);
  }

  /* Per course. */
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  li {
    display: grid;
    grid-template-columns: 170px minmax(0, 1fr) 124px;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) 6px;
    border-radius: var(--radius);
  }

  li:hover {
    background: var(--surface-2);
  }

  .name {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
    font-size: var(--text-md);
  }

  .ellipsis {
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .dot {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 2px;
  }

  .track {
    position: relative;
    height: 12px;
    border-radius: var(--radius-sm);
    background: var(--surface-hover);
  }

  .plan,
  .actual {
    position: absolute;
    left: 0;
  }

  .plan {
    top: 0;
    bottom: 0;
    border: 1px solid var(--chart-plan-border);
    border-radius: var(--radius-sm);
    background: var(--chart-plan);
  }

  .actual {
    top: 2px;
    bottom: 2px;
    border-radius: 0 var(--radius-sm) var(--radius-sm) 0;
  }

  .times {
    text-align: right;
    font-size: var(--text-base);
    font-variant-numeric: tabular-nums;
    color: var(--text-muted);
    white-space: nowrap;
  }

  .strong {
    color: var(--text);
  }

  .line {
    margin: 4px 6px 0;
    min-height: 18px;
    font-size: var(--text-base);
    color: var(--text-muted);
  }

  /* Per week. */
  .plot {
    display: flex;
    gap: var(--space-2);
    height: 200px;
  }

  .axis {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    width: 28px;
    padding-bottom: 22px;
    text-align: right;
    font-size: var(--text-sm);
    color: var(--text-faint);
  }

  .weeks {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .bars {
    flex: 1;
    display: flex;
    gap: 2px;
    border-bottom: 1px solid var(--chart-axis);
    background-image: linear-gradient(var(--grid-line) 1px, transparent 1px);
    background-size: 100% 50%;
  }

  .column {
    position: relative;
    flex: 1 1 0;
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    align-items: center;
  }

  .bar {
    width: 60%;
    max-width: 36px;
    border-radius: var(--radius-sm) var(--radius-sm) 0 0;
    background: var(--chart-bar);
    opacity: 0.85;
    transition: opacity var(--duration-micro) var(--ease-out);
  }

  .bar.current {
    background: var(--chart-bar-current);
  }

  .column:hover .bar {
    opacity: 1;
  }

  /* The planned hours, as a line across the bar. */
  .plan-line {
    position: absolute;
    left: 15%;
    right: 15%;
    height: 2px;
    border-radius: 1px;
    background: var(--chart-plan-line);
  }

  .labels {
    display: flex;
    gap: 2px;
    height: 22px;
    padding-top: 6px;
  }

  .labels span {
    flex: 1 1 0;
    min-width: 0;
    display: flex;
    justify-content: center;
    white-space: nowrap;
    font-size: var(--text-sm);
    line-height: 16px;
    color: var(--text-muted);
  }

  .foot {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: var(--space-2);
    font-size: var(--text-sm);
  }

  .table {
    overflow-x: auto;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-base);
    font-variant-numeric: tabular-nums;
  }

  th,
  td {
    padding: var(--space-2) 10px;
    text-align: right;
    border-bottom: 1px solid var(--border);
  }

  th {
    font-weight: var(--weight-medium);
    color: var(--text-muted);
  }

  th:first-child,
  td:first-child {
    text-align: left;
  }

  .error {
    color: var(--status-behind);
  }
</style>
