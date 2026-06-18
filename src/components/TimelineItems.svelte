<script lang="ts">
  import type { EventRow } from '$lib/types';

  export let events: EventRow[];
  /** Where a drag moves an event (null = into a session). */
  export let fromSessionId: number | null = null;
  /** Dim + hide drag handles (live "pending" events not yet organized). */
  export let pending = false;
  export let isDragging = false;
  /** id of the event currently being dragged, for the source highlight. */
  export let draggingId: number | null = null;
  export let onOpen: (e: EventRow) => void;
  export let onStartDrag: (ev: MouseEvent, e: EventRow, from: number | null) => void;
  /** Show at most this many rows, with a "… N more" reveal. 0 = show all
      (used for the live/pending lists, which are short and current). */
  export let limit = 3;

  interface Run { key: string; label: string; away: boolean; events: EventRow[]; total_ms: number; rep: EventRow; }

  // Whether this list is fully expanded past `limit`.
  let showAll = false;

  // Per-list expansion of compacted runs.
  let expanded = new Set<string>();
  function toggle(key: string) {
    if (expanded.has(key)) expanded.delete(key); else expanded.add(key);
    expanded = expanded;
  }

  // Fold *consecutive* events of one app into a single run. Contiguous-only
  // preserves chronology: a later, separate stretch of the same app is its
  // own run, so "same app at different times" stays visible — only the noise
  // of rapid back-and-forth collapses.
  function compactRuns(list: EventRow[]): Run[] {
    const runs: Run[] = [];
    for (const e of list) {
      const away = e.kind === 'idle_start';
      const ident = e.app ?? e.kind;
      const last = runs[runs.length - 1];
      if (last && last.away === away && (last.events[0].app ?? last.events[0].kind) === ident) {
        last.events.push(e);
      } else {
        runs.push({ key: String(e.id), label: away ? 'Away' : ident, away, events: [e], total_ms: 0, rep: e });
      }
    }
    for (const r of runs) {
      r.total_ms = r.events.reduce((s, e) => s + (e.duration_ms ?? 0), 0);
      r.rep = r.events.reduce((best, e) => ((e.duration_ms ?? 0) > (best.duration_ms ?? 0) ? e : best), r.events[0]);
    }
    return runs;
  }

  function desc(e: EventRow): string {
    const raw = e.llm_desc ?? e.vision_desc ?? e.title ?? '';
    const t = raw.trim();
    if (t.startsWith('{')) {
      try { const o = JSON.parse(t); if (typeof o.activity === 'string') return o.activity; } catch { /* not json */ }
    }
    return t;
  }
  function fmtDur(ms: number): string {
    const s = Math.round(ms / 1000);
    if (s < 60) return `${s}s`;
    const m = Math.floor(s / 60);
    if (m < 60) return `${m}m`;
    return `${Math.floor(m / 60)}h ${m % 60}m`;
  }
  function fmtTime(ts: number): string {
    return new Date(ts).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  }

  $: runs = compactRuns(events);
  // Keep each group scannable: collapsed, show the few rows that best
  // describe the session — the ones the person spent the most time on
  // (an "Away" seam is deprioritised so it never crowds out real work).
  // They're shown in time order so the rail still reads top-to-bottom;
  // "… N more" reveals the full chronological list.
  $: capped = limit > 0 && !showAll && runs.length > limit;
  $: visibleRuns = capped
    ? [...runs]
        .sort((a, b) => (a.away === b.away ? b.total_ms - a.total_ms : a.away ? 1 : -1))
        .slice(0, limit)
        .sort((a, b) => a.events[0].ts - b.events[0].ts)
    : runs;
  // Count hidden *events* (not rows), so a compacted run hidden below the
  // fold still reports how much activity it represents.
  let hiddenCount = 0;
  $: {
    const shown = new Set(visibleRuns.map(r => r.key));
    hiddenCount = runs.filter(r => !shown.has(r.key)).reduce((s, r) => s + r.events.length, 0);
  }
</script>

{#each visibleRuns as run (run.key)}
  {#if run.events.length === 1}
    <div class="tl-item"
      class:tl-item--pending={pending}
      class:dragging-source={isDragging && draggingId === run.events[0].id}
      on:click={() => onOpen(run.events[0])}
      on:keydown={(e) => { if (e.key === 'Enter') onOpen(run.events[0]); }}
      role="button" tabindex="0"
    >
      <span class="tl-item__bullet">·</span>
      <span class="tl-item__app" class:away={run.away}>{run.label}</span>
      <span class="tl-item__title">– {desc(run.events[0])}</span>
      {#if run.events[0].duration_ms}<span class="tl-item__dur">{fmtDur(run.events[0].duration_ms)}</span>{/if}
      {#if run.events[0].kind === 'app_focus' && !pending}
        <span class="tl-item__handle" class:active-drag={isDragging && draggingId === run.events[0].id} role="button" tabindex="-1" on:mousedown={(e) => onStartDrag(e, run.events[0], fromSessionId)} on:click|stopPropagation title="Drag to another group">≡</span>
      {/if}
    </div>
  {:else}
    <!-- Compact run: a contiguous stretch of one app, folded to one row -->
    <div class="tl-item tl-run" class:tl-item--pending={pending}
      on:click={() => toggle(run.key)}
      on:keydown={(e) => { if (e.key === 'Enter') toggle(run.key); }}
      role="button" tabindex="0"
    >
      <span class="tl-item__bullet">·</span>
      <span class="tl-item__app" class:away={run.away}>{run.label}</span>
      <span class="tl-run__count">×{run.events.length}</span>
      <span class="tl-item__title">– {desc(run.rep)}</span>
      <span class="tl-item__dur">{fmtDur(run.total_ms)}</span>
      <span class="tl-run__toggle">{expanded.has(run.key) ? '▾' : '▸'}</span>
    </div>
    {#if expanded.has(run.key)}
      <div class="tl-run__children">
        {#each run.events as event (event.id)}
          <div class="tl-item tl-item--sub"
            class:dragging-source={isDragging && draggingId === event.id}
            on:click={() => onOpen(event)}
            on:keydown={(e) => { if (e.key === 'Enter') onOpen(event); }}
            role="button" tabindex="0"
          >
            <span class="tl-item__time">{fmtTime(event.ts)}</span>
            <span class="tl-item__title">– {desc(event)}</span>
            {#if event.duration_ms}<span class="tl-item__dur">{fmtDur(event.duration_ms)}</span>{/if}
            {#if event.kind === 'app_focus' && !pending}
              <span class="tl-item__handle" class:active-drag={isDragging && draggingId === event.id} role="button" tabindex="-1" on:mousedown={(e) => onStartDrag(e, event, fromSessionId)} on:click|stopPropagation title="Drag to another group">≡</span>
            {/if}
          </div>
        {/each}
      </div>
    {/if}
  {/if}
{/each}

{#if capped}
  <button class="tl-more" on:click={() => (showAll = true)}>… {hiddenCount} more</button>
{:else if limit > 0 && showAll && runs.length > limit}
  <button class="tl-more" on:click={() => (showAll = false)}>show less</button>
{/if}

<style>
  .tl-item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 10px;
    border-radius: 6px;
    font-size: 14px;
    color: var(--ink);
    transition: background var(--t-fast) var(--ease);
    cursor: pointer;
  }

  .tl-item:hover { background: var(--row-hover); }

  .tl-item__bullet { color: var(--ink-faint); font-size: 16px; }
  .tl-item__app { font-weight: 600; }

  .tl-item--pending { opacity: 0.55; }

  /* Compacted run: a contiguous stretch of one app folded to a single row */
  .tl-run__count {
    font-size: 11px;
    color: var(--ink-soft);
    background: var(--paper-panel);
    border-radius: var(--r-pill);
    padding: 0 6px;
    flex-shrink: 0;
  }

  .tl-run__toggle {
    color: var(--ink-faint);
    font-size: 11px;
    flex-shrink: 0;
    margin-left: 6px;
  }

  .tl-run__children {
    margin-left: 18px;
    padding-left: 8px;
    border-left: 1.5px solid var(--divider);
  }

  .tl-item--sub { font-size: 13px; }

  .tl-item__time {
    color: var(--ink-faint);
    font-size: 12px;
    flex-shrink: 0;
    font-variant-numeric: tabular-nums;
  }

  /* Away rows read as seams, not activities */
  .tl-item__app.away {
    font-weight: 400;
    font-style: italic;
    color: var(--ink-faint);
  }

  .tl-item__title {
    color: var(--ink-soft);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    flex: 1;
    min-width: 0;
  }

  .tl-item__dur {
    color: var(--ink-faint);
    font-size: 12px;
    flex-shrink: 0;
  }

  .tl-item__handle {
    color: var(--ink-faint);
    cursor: grab;
    font-size: 16px;
    flex-shrink: 0;
    padding: 2px 6px;
    border-radius: 4px;
    transition: background var(--t-fast) var(--ease);
    user-select: none;
    margin-left: auto;
  }

  .tl-item__handle:hover {
    background: var(--paper-panel);
    color: var(--ink-soft);
  }

  .tl-item__handle.active-drag {
    background: var(--brand-orange);
    color: var(--on-orange);
  }

  /* Source event dims while being dragged */
  .tl-item.dragging-source {
    opacity: 0.35;
    outline: 2px dashed var(--brand-orange);
    outline-offset: -2px;
  }

  /* "… N more" / "show less" reveal under a truncated group */
  .tl-more {
    margin: 2px 0 2px 28px;
    padding: 3px 8px;
    border: none;
    background: none;
    color: var(--ink-soft);
    font-size: 13px;
    cursor: pointer;
    border-radius: 6px;
    transition: background var(--t-fast) var(--ease);
  }
  .tl-more:hover { background: var(--row-hover); color: var(--ink); }
</style>
