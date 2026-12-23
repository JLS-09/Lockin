<script lang="ts" module>
  import type { ClassBlock, StudySession } from "$lib/api";

  /** What the card is about, and where that block and its day are in the window. */
  export type CardSubject = { block: DOMRect; day: DOMRect } & (
    | { kind: "class"; item: ClassBlock }
    | { kind: "session"; item: StudySession }
  );
</script>

<script lang="ts">
  // The card beside a block of the week while you point at it: everything about
  // the class or study session, also what doesn't fit in the block. It stays in
  // the page, on a layer of its own: going from block to block, it glides along
  // without redrawing the week.
  import type { Activity, BlockProfile, Course, FilterRule } from "$lib/api";
  import StatusIcon from "$lib/components/StatusIcon.svelte";
  import { formatDate, formatTime, t } from "$lib/i18n/index.svelte";
  import { sessionAbout, sessionTimes } from "$lib/session/labels";
  import { hoursText } from "$lib/session/live.svelte";
  import { isIgnored } from "$lib/api";
  import { ignoringRule, kindLabel } from "$lib/week/labels";

  let {
    subject,
    courses,
    activities,
    rules,
    profiles,
    statusOf,
  }: {
    /** null: no card. */
    subject: CardSubject | null;
    courses: Map<string, Course>;
    activities: Activity[];
    rules: FilterRule[];
    profiles: BlockProfile[];
    /** A session's status (the running one may have started since loading). */
    statusOf: (session: StudySession) => string;
  } = $props();

  const WIDTH = 250;
  const GAP = 6;
  const MAX_ACTIVITIES = 6;

  // The last subject stays while the card fades out.
  let shown = $state.raw<CardSubject | null>(null);
  let height = $state(0);
  /** Glide to the next place. Not to the first one, and not with a fast mouse:
   *  then it would trail behind, so it's there at once. */
  let gliding = $state(false);

  let wasVisible = false;
  let lastStep = 0;

  $effect.pre(() => {
    const next = subject;
    gliding = next !== null && wasVisible && performance.now() - lastStep > 150;
    lastStep = performance.now();
    wasVisible = next !== null;
    if (next) shown = next;
  });

  const place = $derived.by(() => {
    if (!shown) return { x: 0, y: 0 };
    // Right of the day, or left of it when there's no room.
    const right = shown.day.right + GAP;
    const x = right + WIDTH < window.innerWidth ? right : shown.day.left - GAP - WIDTH;
    // At the block's top, but always wholly in the window.
    const y = Math.max(GAP, Math.min(shown.block.top, window.innerHeight - height - GAP));
    return { x: Math.round(x), y: Math.round(y) };
  });

  const course = $derived(shown?.item.courseId ? courses.get(shown.item.courseId) : undefined);
  const own = $derived(
    shown?.kind === "class" ? activities.filter((a) => a.blockId === shown?.item.id) : [],
  );

  function duration(item: { startAt: string; endAt: string }): string {
    return hoursText((new Date(item.endAt).getTime() - new Date(item.startAt).getTime()) / 1000);
  }

  /** "Ignored by rule …", for an ignored class that's shown. */
  function whyIgnored(block: ClassBlock): string {
    const rule = ignoringRule(block, rules);
    if (rule) return t("block.ignoredByRule", { rule: rule.pattern });
    return t(block.ignoredOverride ? "block.ignoredByHand" : "block.ignored");
  }

  /** "Moved · was Fri 13:00" */
  function movedText(block: ClassBlock): string {
    if (!block.movedFrom) return t("block.moved");
    const from = new Date(block.movedFrom);
    return t("block.movedFrom", { from: `${formatDate(from, { weekday: "short" })} ${formatTime(from)}` });
  }
</script>

{#if shown}
  <div
    class="place"
    class:visible={subject !== null}
    class:gliding
    style:width="{WIDTH}px"
    style:transform="translate({place.x}px, {place.y}px)"
    bind:offsetHeight={height}
    aria-hidden="true"
  >
    <div class="card">
      {#if shown.kind === "class"}
        {@const block = shown.item}
        <span class="title" style:--course={course?.color ?? "var(--text-faint)"}>
          <span class="dot"></span>{course?.name ?? block.title}
        </span>
        <span>
          {[kindLabel(block.kind), `${formatTime(new Date(block.startAt))}–${formatTime(new Date(block.endAt))}`]
            .filter(Boolean)
            .join(" · ")}
        </span>
        {#if block.location}<span>{block.location}</span>{/if}
        {#if block.status === "cancelled"}<span class="cancelled">{t("block.cancelled")}</span>{/if}
        {#if block.status === "moved"}<span>{movedText(block)}</span>{/if}
        {#if isIgnored(block)}<span>{whyIgnored(block)}</span>{/if}
        {#if own.length > 0}
          <ul>
            {#each own.slice(0, MAX_ACTIVITIES) as activity (activity.id)}
              <li class:done={activity.done}>
                <StatusIcon status={activity.done ? "done" : "planned"} size={13} />
                {activity.title}
              </li>
            {/each}
            {#if own.length > MAX_ACTIVITIES}
              <li>{t("blocked.more", { count: own.length - MAX_ACTIVITIES })}</li>
            {/if}
          </ul>
        {/if}
      {:else}
        {@const session = shown.item}
        {@const about = sessionAbout(session, courses)}
        {@const profile = profiles.find((p) => p.id === session.profileId)}
        <span class="title">{t("session.untitled")}</span>
        <span>{sessionTimes(session)} · {t("card.hours", { time: duration(session) })}</span>
        {#if about}<span>{about}</span>{/if}
        {#if profile}<span>{t("session.profile", { name: profile.name })}</span>{/if}
        <span>{t(`session.status.${statusOf(session)}` as "session.status.done")}</span>
      {/if}
    </div>
  </div>
{/if}

<style>
  .place {
    position: fixed;
    left: 0;
    top: 0;
    /* Above the pet, under the "Undo" toasts. */
    z-index: 6;
    opacity: 0;
    pointer-events: none;
    will-change: transform, opacity;
    transition: opacity var(--duration-hover) var(--ease-out);
  }

  .place.visible {
    opacity: 1;
  }

  .place.gliding {
    transition:
      transform var(--duration-micro) var(--ease-out),
      opacity var(--duration-hover) var(--ease-out);
  }

  .card {
    padding: 10px 12px;
    border: 1px solid var(--border-dashed);
    border-radius: var(--radius);
    background: var(--surface-2);
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: var(--text-sm);
    color: var(--text-muted);
  }

  .title {
    display: flex;
    align-items: baseline;
    gap: 6px;
    font-size: var(--text-base);
    font-weight: var(--weight-bold);
    color: var(--text);
  }

  .dot {
    width: 8px;
    height: 8px;
    flex: none;
    border-radius: 2px;
    background: var(--course);
  }

  .cancelled {
    font-weight: var(--weight-bold);
    color: var(--text-cancelled);
  }

  ul {
    margin: var(--space-1) 0 0;
    padding: 6px 0 0;
    border-top: 1px solid var(--border);
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  li {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--text);
  }

  li.done {
    color: var(--text-done);
  }
</style>
