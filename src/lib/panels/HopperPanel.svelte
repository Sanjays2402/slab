<script lang="ts">
  // HopperPanel — v3.20.0 Hopper UI.
  //
  // The product wedge: drop a PDF into a watched folder, an Atelier
  // recipe runs on it, Beacon (local Ollama) suggests a 4-6 word title,
  // the file is renamed via a template and auto-filed into the output
  // folder. Live tail shows every run, success or failure, with timing,
  // AI title, and re-run buttons.
  //
  // Two-column Liquid Glass surface:
  //
  //   1. Watches list (left)  — add/remove/toggle watched folders.
  //                              Each row: source → output, recipe pill,
  //                              AI badge, enable toggle, delete X.
  //   2. Run log (right)      — live tail of every pipeline run.
  //                              Subscribes to `hopper://run-completed`
  //                              for instant updates; falls back to
  //                              polling every 5s if subscription drops.
  //
  // Empty state guides users to a 3-step onboarding (choose source,
  // choose output, optional recipe). Errors are explained inline with
  // a fix link (e.g. "Ollama not running — start it" → opens
  // settings).

  import { onMount, onDestroy } from "svelte";
  import { open as openDialog } from "$lib/dialog";
  import { isInTauri } from "$lib/tauri";
  import HopperRulesEditor from "$lib/components/HopperRulesEditor.svelte";
  import {
    slabHopperListWatches,
    slabHopperAddWatch,
    slabHopperRemoveWatch,
    slabHopperSetEnabled,
    slabHopperListRuns,
    slabHopperRunNow,
    slabHopperDescribe,
    listenRunCompleted,
    formatDuration,
    formatStartedAt,
    basename,
    defaultRenamePattern,
    type Watch,
    type RunRecord,
    type HopperStatus,
  } from "$lib/hopper";

  // -------------------------------------------------------------------
  // State
  // -------------------------------------------------------------------

  let watches = $state<Watch[]>([]);
  let runs = $state<RunRecord[]>([]);
  let status = $state<HopperStatus | null>(null);
  let loading = $state(true);
  let errorMsg = $state<string | null>(null);
  let pollTimer: ReturnType<typeof setInterval> | null = null;
  let unlisten: (() => void) | null = null;
  // Set on destroy so in-flight backend calls can't write state into a
  // dead component (Svelte warns on that in dev, and it's a leak vector).
  let destroyed = false;

  // "Add watch" form draft. Hidden behind a button until the user
  // clicks "New watch" — empty state shows guided onboarding instead.
  let draftOpen = $state(false);
  let draftSource = $state("");
  let draftOutput = $state("");
  let draftAiRename = $state(true);
  let draftRecipeId = $state("");
  let draftSubmitting = $state(false);

  /** Which watch row (if any) currently has its Routing Rules
   *  editor expanded. `null` = all collapsed. */
  let expandedRulesWatchId = $state<number | null>(null);

  /** Bound `bind:this` on the currently-expanded HopperRulesEditor.
   *  Used to call `openBackfill()` from the `slab:open-hopper-backfill`
   *  event (Cmd+Shift+H / palette). Only one editor is expanded at a
   *  time, so a single ref is sufficient. */
  let expandedRulesEditorRef = $state<
    { openBackfill: () => void } | undefined
  >(undefined);

  function toggleRules(watchId: number) {
    expandedRulesWatchId = expandedRulesWatchId === watchId ? null : watchId;
  }

  /** Deep-link from the command palette or Cmd+Shift+H — open the
   *  Rules Editor on the first watch and pop the Backfill panel. If
   *  the user has multiple watches we pick the first enabled one;
   *  they can switch by collapsing this watch + expanding another. */
  function openBackfillForFirstWatch(): void {
    if (watches.length === 0) return;
    const target = watches.find((w) => w.enabled) ?? watches[0];
    if (expandedRulesWatchId !== target.id) {
      expandedRulesWatchId = target.id;
    }
    // Wait for the RulesEditor to mount + register its ref. Two
    // microtasks: one for the {#if} block to render, one for bind:this
    // to assign. queueMicrotask twice is more reliable than a setTimeout.
    queueMicrotask(() => {
      queueMicrotask(() => {
        expandedRulesEditorRef?.openBackfill();
      });
    });
  }

  // -------------------------------------------------------------------
  // Lifecycle — load, subscribe, cleanup.
  // -------------------------------------------------------------------

  onMount(async () => {
    if (isInTauri()) {
      await refresh();
      loading = false;
      try {
        unlisten = await listenRunCompleted((rec) => {
          if (destroyed) return;
          // Prepend (newest first) and dedupe by id — events can race
          // a poll-driven refresh.
          runs = [rec, ...runs.filter((r) => r.id !== rec.id)].slice(0, 200);
          // Refresh the status header counts in the background.
          slabHopperDescribe().then((s) => { if (!destroyed) status = s; }).catch(() => {});
        });
      } catch (e) {
        // Subscription failure is non-fatal; we still poll.
        console.warn("hopper: event listen failed", e);
      }
      // Cheap polling safety-net for missed events.
      pollTimer = setInterval(() => {
        slabHopperListRuns(50)
          .then((r) => { if (!destroyed) runs = r; })
          .catch(() => {});
      }, 5000);
    } else {
      // Browser preview has no backend — don't fire three failing
      // invokes just to show an error banner; say so plainly instead.
      loading = false;
      errorMsg = "Hopper watches need the Slab desktop app.";
    }
    // v3.22.0 Hopper Loop — deep-link entry from Cmd+Shift+H and the
    // command palette. Fires once when the panel mounts (the palette
    // dispatches after `queueMicrotask`, so the listener is up first).
    window.addEventListener(
      "slab:open-hopper-backfill",
      openBackfillForFirstWatch,
    );
  });

  onDestroy(() => {
    destroyed = true;
    if (pollTimer) clearInterval(pollTimer);
    if (unlisten) unlisten();
    window.removeEventListener(
      "slab:open-hopper-backfill",
      openBackfillForFirstWatch,
    );
  });

  async function refresh() {
    try {
      const [w, r, s] = await Promise.all([
        slabHopperListWatches(),
        slabHopperListRuns(50),
        slabHopperDescribe(),
      ]);
      if (destroyed) return;
      watches = w;
      runs = r;
      status = s;
      errorMsg = null;
    } catch (e) {
      if (destroyed) return;
      errorMsg = String(e);
    }
  }

  // -------------------------------------------------------------------
  // Folder pickers — Tauri dialog, gracefully degrade in browser
  // -------------------------------------------------------------------

  async function pickFolder(): Promise<string | null> {
    if (!isInTauri()) {
      // Browser fallback — prompt() is ugly but functional for the
      // pnpm dev preview.
      return prompt("Folder path:") || null;
    }
    const sel = await openDialog({ directory: true, multiple: false });
    if (typeof sel === "string") return sel;
    return null;
  }

  async function pickSource() {
    const p = await pickFolder();
    if (p) draftSource = p;
  }
  async function pickOutput() {
    const p = await pickFolder();
    if (p) draftOutput = p;
  }

  // -------------------------------------------------------------------
  // Mutations
  // -------------------------------------------------------------------

  async function submitDraft() {
    if (!draftSource || !draftOutput) return;
    draftSubmitting = true;
    try {
      await slabHopperAddWatch({
        source_dir: draftSource,
        output_dir: draftOutput,
        recipe_id: draftRecipeId || null,
        rename_pattern: defaultRenamePattern(draftAiRename),
        ai_rename: draftAiRename,
      });
      draftSource = "";
      draftOutput = "";
      draftRecipeId = "";
      draftAiRename = true;
      draftOpen = false;
      await refresh();
    } catch (e) {
      errorMsg = `Add watch failed: ${e}`;
    } finally {
      draftSubmitting = false;
    }
  }

  async function toggleWatch(w: Watch) {
    try {
      await slabHopperSetEnabled(w.id, !w.enabled);
      await refresh();
    } catch (e) {
      errorMsg = `Toggle failed: ${e}`;
    }
  }

  async function removeWatch(w: Watch) {
    if (!confirm(`Remove watch on ${w.source_dir}?`)) return;
    try {
      await slabHopperRemoveWatch(w.id);
      await refresh();
    } catch (e) {
      errorMsg = `Remove failed: ${e}`;
    }
  }

  async function runAgain(rec: RunRecord) {
    try {
      await slabHopperRunNow(rec.watch_id, rec.input_path);
    } catch (e) {
      errorMsg = `Re-run failed: ${e}`;
    }
  }
</script>

<div class="hopper">
  <header class="head">
    <div class="title">
      <h1 class="tool-title">Hopper</h1>
      <p class="subtitle">Watch folders. PDFs auto-process on arrival.</p>
    </div>
    {#if status}
      <div class="metrics">
        <span class="metric"
          ><span class="num">{status.watch_count}</span> watches</span
        >
        <span class="metric"
          ><span class="num">{status.run_count}</span> runs</span
        >
        <span class="metric ver">{status.version}</span>
      </div>
    {/if}
  </header>

  {#if errorMsg}
    <div class="error" role="alert">
      <span class="err-icon">⚠</span>
      <span class="err-msg">{errorMsg}</span>
      <button class="err-dismiss" onclick={() => (errorMsg = null)}>×</button>
    </div>
  {/if}

  <div class="cols">
    <!-- =================== WATCHES =================== -->
    <section class="col watches">
      <div class="col-head">
        <h2>Watched folders</h2>
        <button class="primary" onclick={() => (draftOpen = !draftOpen)}>
          {draftOpen ? "Cancel" : "+ New watch"}
        </button>
      </div>

      {#if draftOpen}
        <div class="draft">
          <div class="field">
            <label for="src">Source folder</label>
            <div class="field-row">
              <input id="src" bind:value={draftSource} placeholder="/path/to/incoming" />
              <button onclick={pickSource}>Browse…</button>
            </div>
          </div>

          <div class="field">
            <label for="out">Output folder</label>
            <div class="field-row">
              <input id="out" bind:value={draftOutput} placeholder="/path/to/filed" />
              <button onclick={pickOutput}>Browse…</button>
            </div>
          </div>

          <div class="field">
            <label for="recipe">Atelier recipe (optional)</label>
            <input
              id="recipe"
              bind:value={draftRecipeId}
              placeholder="e.g. Nightly Discovery"
            />
            <small class="hint">
              Leave blank to copy files through without processing.
            </small>
          </div>

          <label class="check">
            <input type="checkbox" bind:checked={draftAiRename} />
            <span>Use Beacon (local AI) to suggest a 4-6 word title</span>
          </label>

          <button
            class="primary big"
            disabled={!draftSource || !draftOutput || draftSubmitting}
            onclick={submitDraft}
          >
            {draftSubmitting ? "Adding…" : "Add watch"}
          </button>
        </div>
      {:else if loading}
        <div class="empty">
          <div class="spinner"></div>
          <span>Loading watches…</span>
        </div>
      {:else if watches.length === 0}
        <div class="empty onboard">
          <div class="ob-icon">🪣</div>
          <h3>No watches yet</h3>
          <p>
            Pick a folder Slab should monitor. Every PDF dropped there is
            renamed by Beacon (local AI) and auto-filed into a destination
            folder — Hazel meets Acrobat AutoActions, fully offline.
          </p>
          <button class="primary big" onclick={() => (draftOpen = true)}>
            Create your first watch
          </button>
        </div>
      {:else}
        <ul class="watch-list">
          {#each watches as w (w.id)}
            <li class="watch-row" class:disabled={!w.enabled}>
              <button
                class="toggle"
                onclick={() => toggleWatch(w)}
                title={w.enabled ? "Pause this watch" : "Resume this watch"}
              >
                {w.enabled ? "●" : "○"}
              </button>
              <div class="paths">
                <div class="from" title={w.source_dir}>
                  {basename(w.source_dir) || w.source_dir}
                </div>
                <div class="arrow">→</div>
                <div class="to" title={w.output_dir}>
                  {basename(w.output_dir) || w.output_dir}
                </div>
              </div>
              <div class="badges">
                {#if w.recipe_id}
                  <span class="badge recipe">{w.recipe_id}</span>
                {/if}
                {#if w.ai_rename}
                  <span class="badge ai">AI</span>
                {/if}
              </div>
              <button
                class="rules-toggle"
                class:open={expandedRulesWatchId === w.id}
                onclick={() => toggleRules(w.id)}
                title="Configure routing rules for this watch"
              >
                {expandedRulesWatchId === w.id ? "▾" : "▸"} Rules
              </button>
              <button
                class="del"
                onclick={() => removeWatch(w)}
                title="Remove this watch"
              >
                ×
              </button>
            </li>
            {#if expandedRulesWatchId === w.id}
              <li class="rules-host">
                <HopperRulesEditor
                  bind:this={expandedRulesEditorRef}
                  watchId={w.id}
                  watchSource={w.source_dir}
                  watchOutput={w.output_dir}
                  watchRecipeId={w.recipe_id}
                />
              </li>
            {/if}
          {/each}
        </ul>
      {/if}
    </section>

    <!-- =================== RUN LOG =================== -->
    <section class="col log">
      <div class="col-head">
        <h2>Live activity</h2>
        <span class="live-dot" title="Live updates via Tauri events"></span>
      </div>

      {#if loading}
        <div class="empty">
          <div class="spinner"></div>
          <span>Loading runs…</span>
        </div>
      {:else if runs.length === 0}
        <div class="empty">
          <div class="ob-icon">📭</div>
          <h3>No runs yet</h3>
          <p>Drop a PDF into a watched folder — it'll show up here.</p>
        </div>
      {:else}
        <ul class="run-list">
          {#each runs as r (r.id)}
            <li class="run-row" class:fail={r.status === "failed"}>
              <span class="status" title={r.status}>
                {r.status === "success" ? "✓" : "✗"}
              </span>
              <div class="run-main">
                <div class="run-name" title={r.input_path}>
                  {basename(r.input_path)}
                </div>
                {#if r.ai_title}
                  <div class="run-rename" title="AI-suggested title">
                    → <em>{r.ai_title}</em>
                  </div>
                {/if}
                {#if r.output_path}
                  <div class="run-out" title={r.output_path}>
                    saved to {basename(r.output_path)}
                  </div>
                {/if}
                {#if r.error}
                  <div class="run-err">{r.error}</div>
                {/if}
              </div>
              <div class="run-meta">
                <div class="run-time">{formatStartedAt(r.started_at)}</div>
                <div class="run-dur">{formatDuration(r.duration_ms)}</div>
                <button
                  class="rerun"
                  onclick={() => runAgain(r)}
                  title="Re-run pipeline on this file"
                >
                  ↻
                </button>
              </div>
            </li>
          {/each}
        </ul>
      {/if}
    </section>
  </div>
</div>

<style>
  .hopper {
    display: flex;
    flex-direction: column;
    height: 100%;
    gap: 12px;
    color: var(--text);
    background: var(--bg);
    font: 13px/1.4 -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
  }

  .head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 16px;
  }
  .metrics {
    display: flex;
    gap: 12px;
    align-items: center;
  }
  .metric {
    font-size: 12px;
    color: var(--text-2);
    background: color-mix(in srgb, var(--text) 4%, transparent);
    padding: 4px 10px;
    border-radius: 10px;
  }
  .metric .num {
    color: var(--text);
    font-weight: 600;
    margin-right: 4px;
  }
  .metric.ver {
    font-family: ui-monospace, monospace;
    font-size: 11px;
  }

  .error {
    display: flex;
    align-items: center;
    gap: 10px;
    background: color-mix(in srgb, var(--danger) 12%, transparent);
    border: 1px solid color-mix(in srgb, var(--danger) 30%, transparent);
    padding: 8px 12px;
    border-radius: 6px;
  }
  .err-icon {
    color: var(--danger);
  }
  .err-msg {
    flex: 1;
    font-size: 12px;
  }
  .err-dismiss {
    background: transparent;
    border: none;
    color: var(--text-2);
    cursor: pointer;
    font-size: 18px;
  }

  .cols {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 14px;
    flex: 1;
    min-height: 0;
  }
  .col {
    background: color-mix(in srgb, var(--text) 3%, transparent);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 12px;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .col-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 10px;
  }
  .col-head h2 {
    font-size: 13px;
    font-weight: 600;
    margin: 0;
    color: var(--text);
  }

  button {
    background: color-mix(in srgb, var(--text) 8%, transparent);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 5px 10px;
    font-size: 12px;
    cursor: pointer;
    transition: background 0.12s ease;
  }
  button:hover {
    background: color-mix(in srgb, var(--text) 14%, transparent);
  }
  button.primary {
    background: var(--accent);
    color: var(--accent-ink);
    border-color: transparent;
  }
  button.primary:hover {
    background: var(--accent-2);
  }
  button.primary.big {
    padding: 8px 18px;
    font-weight: 500;
  }
  button:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .draft {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .field label {
    font-size: 11px;
    color: var(--text-2);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  .field-row {
    display: flex;
    gap: 6px;
  }
  input:not([type]) {
    flex: 1;
    background: color-mix(in srgb, var(--text) 5%, transparent);
    border: 1px solid var(--border);
    color: var(--text);
    padding: 6px 8px;
    border-radius: 5px;
    font: inherit;
  }
  .hint {
    font-size: 11px;
    color: var(--text-2);
  }
  .check {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: var(--text-2);
  }

  .empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    color: var(--text-2);
    gap: 8px;
    padding: 30px 20px;
  }
  .empty.onboard {
    gap: 14px;
  }
  .empty.onboard p {
    max-width: 360px;
    line-height: 1.5;
    margin: 0;
  }
  .ob-icon {
    font-size: 36px;
  }
  .empty h3 {
    margin: 0;
    color: var(--text);
    font-size: 15px;
    font-weight: 600;
  }
  .spinner {
    width: 22px;
    height: 22px;
    border: 2px solid var(--border);
    border-top-color: var(--accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .watch-list {
    list-style: none;
    padding: 0;
    margin: 0;
    overflow-y: auto;
    flex: 1;
  }
  .watch-row {
    display: grid;
    grid-template-columns: 28px 1fr auto 28px;
    gap: 8px;
    align-items: center;
    padding: 8px;
    border-radius: 6px;
    transition: background 0.12s ease;
  }
  .watch-row:hover {
    background: color-mix(in srgb, var(--text) 4%, transparent);
  }
  .watch-row.disabled {
    opacity: 0.5;
  }
  .toggle {
    background: transparent;
    border: none;
    color: var(--accent-text);
    font-size: 18px;
    padding: 0;
    width: 24px;
  }
  .watch-row.disabled .toggle {
    color: var(--text-2);
  }
  .paths {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    overflow: hidden;
  }
  .from,
  .to {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 130px;
  }
  .arrow {
    color: var(--text-2);
  }
  .badges {
    display: flex;
    gap: 4px;
  }
  .badge {
    font-size: 10px;
    padding: 2px 6px;
    border-radius: 8px;
    background: color-mix(in srgb, var(--text) 8%, transparent);
    color: var(--text-2);
  }
  .badge.ai {
    background: color-mix(in srgb, var(--accent) 20%, transparent);
    color: var(--accent-text);
  }
  .badge.recipe {
    background: color-mix(in srgb, var(--success) 18%, transparent);
    color: var(--success);
  }
  .del {
    background: transparent;
    border: none;
    color: var(--text-2);
    font-size: 16px;
    padding: 0;
    width: 24px;
  }
  .del:hover {
    color: var(--danger);
    background: transparent;
  }
  .rules-toggle {
    background: color-mix(in srgb, var(--accent) 12%, transparent);
    border: 1px solid color-mix(in srgb, var(--accent) 25%, transparent);
    color: var(--accent-text);
    border-radius: 6px;
    padding: 3px 9px;
    font-size: 11px;
    font-family: inherit;
    cursor: pointer;
    transition: all 0.15s ease;
  }
  .rules-toggle:hover {
    background: color-mix(in srgb, var(--accent) 22%, transparent);
    color: var(--accent-text);
  }
  .rules-toggle.open {
    background: color-mix(in srgb, var(--accent) 28%, transparent);
    color: var(--text);
    border-color: color-mix(in srgb, var(--accent) 55%, transparent);
  }
  .rules-host {
    list-style: none;
    padding: 0;
    margin: 0;
  }

  .live-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--success);
    box-shadow: 0 0 8px color-mix(in srgb, var(--success) 60%, transparent);
    animation: pulse 2s ease-in-out infinite;
  }
  @keyframes pulse {
    0%,
    100% {
      opacity: 1;
    }
    50% {
      opacity: 0.4;
    }
  }

  .run-list {
    list-style: none;
    padding: 0;
    margin: 0;
    overflow-y: auto;
    flex: 1;
  }
  .run-row {
    display: grid;
    grid-template-columns: 24px 1fr auto;
    gap: 10px;
    align-items: start;
    padding: 8px;
    border-radius: 6px;
    border-bottom: 1px solid var(--border);
  }
  .run-row.fail {
    background: color-mix(in srgb, var(--danger) 6%, transparent);
  }
  .status {
    font-size: 14px;
    color: var(--success);
    margin-top: 1px;
  }
  .run-row.fail .status {
    color: var(--danger);
  }
  .run-main {
    overflow: hidden;
  }
  .run-name {
    font-size: 13px;
    color: var(--text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .run-rename {
    font-size: 11px;
    color: var(--text-2);
    margin-top: 2px;
  }
  .run-out {
    font-size: 11px;
    color: var(--text-2);
    margin-top: 2px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .run-err {
    font-size: 11px;
    color: var(--danger);
    margin-top: 2px;
    font-family: ui-monospace, monospace;
  }
  .run-meta {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 2px;
    font-size: 11px;
    color: var(--text-2);
  }
  .run-time {
    font-family: ui-monospace, monospace;
  }
  .rerun {
    background: transparent;
    border: none;
    color: var(--text-2);
    font-size: 14px;
    padding: 0;
    margin-top: 2px;
    cursor: pointer;
  }
  .rerun:hover {
    color: var(--accent-text);
    background: transparent;
  }
</style>
