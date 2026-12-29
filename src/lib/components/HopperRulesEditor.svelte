<script lang="ts">
  // HopperRulesEditor — v3.21.0 "Hopper Conditions" wow surface.
  //
  // For a given watch, lets the user write an ordered chain of routing
  // rules. Each rule says "IF this predicate matches, THEN route the
  // file through this recipe / output dir / rename pattern instead of
  // the watch defaults". First match wins; non-matches fall through.
  //
  // The wow is the right-hand live preview pane: shows up to five
  // candidate filenames (last log rows + a user-typed test filename)
  // and renders green/grey chips per rule indicating which would match.
  // Updates within ~150ms of any edit — the test runs entirely in Rust
  // against the in-flight, unsaved rule list, so users see "yes this
  // catches my tax PDFs" before clicking Save.
  //
  // Auto-save is debounced 600ms after the last edit; an explicit
  // "Saved ✓" toast confirms persistence.
  //
  // Persisted as JSON in `watches.rules_json`. See
  // `src-tauri/src/pdf/hopper/rules.rs` and `cmds.rs` for the backend.

  import { onMount } from "svelte";
  import { save as saveDialog } from "$lib/dialog";
  import {
    slabHopperGetRules,
    slabHopperSetRules,
    slabHopperTestRules,
    slabHopperListRuns,
    slabHopperRuleCoverage,
    slabHopperSampleDrilldown,
    slabHopperExportDrilldownCsv,
    slabHopperExportDrilldownJson,
    slabHopperExportCoverageCsv,
    slabHopperExportCoverageJson,
    suggestDrilldownExportFilename,
    suggestCoverageExportFilename,
    fallthroughPercent,
    ruleMatchPercent,
    ruleCoverageDiagnostic,
    summarizeCoverage,
    summarizeCoverageHealth,
    ruleBucket,
    FALLTHROUGH_BUCKET,
    sampleBucketEquals,
    describeDrilldown,
    describeBucket,
    filterCoverageByDiagnostic,
    coverageHealthClickTarget,
    formatCoverageFilterSummary,
    planDeadRuleReorder,
    applyReorderProposal,
    formatReorderProposal,
    reorderProposalConfidence,
    describeReorderConfidence,
    applyReorderProposalsBatch,
    summarizeBatchReorderOutcome,
    describeSkipReason,
    worstReorderConfidence,
    describeProposalBatch,
    captureUndoEntry,
    computeUndoStatus,
    describeUndoStatus,
    summarizeReorderEffect,
    pushUndoEntry,
    popUndoEntry,
    selectActiveUndo,
    UNDO_RING_CAPACITY,
    computeUndoJumpPlan,
    describeUndoJumpPlan,
    canApplyUndoJump,
    jumpToUndoEntry,
    summarizeRingForJump,
    resolveUndoShortcut,
    detectUndoShortcutPlatform,
    formatUndoShortcutChord,
    buildJumpableRows,
    nextFocusableJumpIndex,
    countFocusableJumpRows,
    type UndoShortcutPlatform,
    formatJumpableRowTimestamp,
    summarizeRingHealth,
    describeRingHealth,
    toggleCaptureTimestampMode,
    describeCaptureTimestampMode,
    type CaptureTimestampMode,
    moveRuleToIndex,
    describeRuleMove,
    dropEdgeFromOffset,
    resolveDropIndex,
    isNoopDrop,
    resolveRuleReorderKey,
    type DropEdge,
    COVERAGE_FILTER_KINDS,
    PREDICATE_KINDS,
    predicateLabel,
    emptyPredicate,
    emptyAction,
    formatPredicate,
    basename,
    type Rule,
    type RulePredicate,
    type RuleTestResult,
    type RuleCoverageReport,
    type CoverageDiagnosticFilter,
    type ReorderProposal,
    type ReorderProposalConfidence,
    type ReorderUndoEntry,
    type SampleBucket,
    type SampleDrilldown,
  } from "$lib/hopper";
  import HopperBackfillPanel from "./HopperBackfillPanel.svelte";

  // -------------------------------------------------------------------
  // Props
  // -------------------------------------------------------------------

  interface Props {
    watchId: number;
    watchSource: string;
    watchOutput: string;
    watchRecipeId: string | null;
  }

  let { watchId, watchSource, watchOutput, watchRecipeId }: Props = $props();

  // -------------------------------------------------------------------
  // State
  // -------------------------------------------------------------------

  let rules = $state<Rule[]>([]);
  let loading = $state(true);
  let saving = $state(false);
  let savedAt = $state<number | null>(null);
  let errorMsg = $state<string | null>(null);

  // -------------------------------------------------------------------
  // Slice 166/167 — drag-to-reorder + keyboard reorder (round-34)
  // -------------------------------------------------------------------
  //
  // Until now a rule moved one position per up/down click; dragging
  // rule #9 to #2 took seven clicks. dragFrom is the index of the
  // rule currently being dragged (null when no drag is active);
  // dropIndex is the slice-164-resolved FINAL resting index used to
  // render the insertion indicator; dropEdge tracks which edge of the
  // hovered row the pointer is nearer so the indicator sits in the
  // right gap. reorderAnnounce feeds the aria-live region for the
  // keyboard reorder path (slice 167).
  let dragFrom = $state<number | null>(null);
  let dropIndex = $state<number | null>(null);
  let dropEdge = $state<DropEdge>("before");
  let reorderAnnounce = $state("");

  /** Files the preview pane evaluates against. Seeded from the
   *  watch's recent run log (so users see *their* files) plus a
   *  user-typed test filename for what-if scenarios. */
  let candidateFiles = $state<string[]>([]);
  let testFilename = $state("invoice_acme_2026-05-24.pdf");

  /** matchMatrix[fileIdx] = per-rule preview rows + final routing. */
  let matchMatrix = $state<
    {
      file: string;
      perRule: { matched: boolean }[];
      resolved: RuleTestResult;
    }[]
  >([]);
  let previewing = $state(false);

  let saveTimer: ReturnType<typeof setTimeout> | null = null;
  let previewTimer: ReturnType<typeof setTimeout> | null = null;

  /** v3.40 Slice 82 — coverage analyzer state.
   *  The coverage panel below the rule chain answers "what would my
   *  rules do against my last N real files?". Hidden by default so
   *  the editor isn't busier than it needs to be on first load;
   *  toggled open via the "Coverage" button. */
  let coverageOpen = $state(false);
  let coverageLoading = $state(false);
  let coverage = $state<RuleCoverageReport | null>(null);
  let coverageError = $state<string | null>(null);
  let coverageSampleLimit = $state<number>(100);
  let coverageDebounce: ReturnType<typeof setTimeout> | null = null;

  /** v3.40 Slice 86 — sample drilldown state.
   *  When the user clicks a coverage row, we fetch the list of files
   *  in that bucket and surface them in an in-panel popover. State:
   *  - `openBucket`: which bucket's popover is currently open (null
   *    when nothing is). Identity-stable via `sampleBucketEquals`.
   *  - `drilldown`: the result for `openBucket`, or null while
   *    loading / on error.
   *  - `drilldownLoading` / `drilldownError`: loader status.
   *  - `drilldownPreviewCap`: payload-sized cap, separate from the
   *    coverage `sampleLimit`. Defaults to 25 (matches the server
   *    default); user can bump to see more without re-walking the
   *    sample input. */
  let openBucket = $state<SampleBucket | null>(null);
  let drilldown = $state<SampleDrilldown | null>(null);
  let drilldownLoading = $state(false);
  let drilldownError = $state<string | null>(null);
  let drilldownPreviewCap = $state<number>(25);

  /** v3.40 Slice 91 — drilldown CSV export state.
   *  `drilldownExporting` gates the Export button while the save
   *  dialog + write is in flight; `drilldownExportToast` carries
   *  the 4s success notice ("Exported 23 files as CSV (1.4 KB)")
   *  so the paralegal knows the file landed without staring at the
   *  disk. Slice 96 added the JSON variant; both formats share the
   *  same in-flight gate (a user can't open the save dialog twice)
   *  so a click on the JSON button mid-CSV-export gets ignored. */
  let drilldownExporting = $state(false);
  let drilldownExportToast = $state<string | null>(null);
  let drilldownExportToastTimer: ReturnType<typeof setTimeout> | null = null;

  /** v3.40 Slice 127 — coverage CSV+JSON export state.
   *  Mirrors the drilldown export state above: one in-flight gate
   *  (`coverageExporting`) so back-to-back CSV/JSON clicks don't
   *  pile up; one shared toast cell (`coverageExportToast`) for the
   *  "Exported N rules as CSV/JSON (X.X KB)" success notice;
   *  `coverageExportMenuOpen` controls the inline Export… popover
   *  visibility (CSV/JSON branches live in the popover, not as
   *  sibling buttons, to keep the cov-head action row compact). */
  let coverageExporting = $state(false);
  let coverageExportMenuOpen = $state(false);
  let coverageExportToast = $state<string | null>(null);
  let coverageExportToastTimer: ReturnType<typeof setTimeout> | null = null;

  /** v3.22.0 Hopper Loop — when true, the BackfillPanel overlay is
   *  mounted. Driven by the "Test on this folder" button below and by
   *  the public `openBackfill()` API used by the command palette. */
  let backfillOpen = $state(false);

  /** Public-ish entry point — used by the command palette /
   *  Cmd+Shift+B to open the backfill panel from anywhere. */
  export function openBackfill(): void {
    backfillOpen = true;
  }

  // -------------------------------------------------------------------
  // Load
  // -------------------------------------------------------------------

  onMount(async () => {
    try {
      rules = await slabHopperGetRules(watchId);
      // Seed preview files from this watch's recent runs.
      try {
        const recent = await slabHopperListRuns(20);
        const mine = recent
          .filter((r) => r.watch_id === watchId)
          .map((r) => basename(r.input_path));
        // De-dupe and cap at 4 (test filename is the 5th slot).
        candidateFiles = Array.from(new Set(mine)).slice(0, 4);
      } catch {
        candidateFiles = [];
      }
    } catch (e) {
      errorMsg = `Failed to load rules: ${String(e)}`;
    } finally {
      loading = false;
    }
    schedulePreview(0);
  });

  // -------------------------------------------------------------------
  // Derived: all filenames the preview should evaluate.
  // -------------------------------------------------------------------

  function allPreviewFiles(): string[] {
    const set = new Set<string>();
    for (const f of candidateFiles) if (f) set.add(f);
    if (testFilename.trim()) set.add(testFilename.trim());
    return Array.from(set).slice(0, 5);
  }

  // -------------------------------------------------------------------
  // Live preview — runs every rule against every file via the Rust
  // test endpoint (uses the in-flight unsaved `rules` array).
  // -------------------------------------------------------------------

  async function recomputePreview() {
    previewing = true;
    try {
      const files = allPreviewFiles();
      const next: typeof matchMatrix = [];
      for (const file of files) {
        // Per-rule individual evaluation: ask the server for each
        // single-rule chain, so we know which specific rule(s) matched.
        const perRule: { matched: boolean }[] = [];
        for (const r of rules) {
          const single = await slabHopperTestRules(watchId, file, {
            candidateRules: [r],
          });
          perRule.push({ matched: single.matched_index !== null });
        }
        // Then ask for the resolved routing (first-match-wins over full chain).
        const resolved = await slabHopperTestRules(watchId, file, {
          candidateRules: rules,
        });
        next.push({ file, perRule, resolved });
      }
      matchMatrix = next;
    } catch (e) {
      console.warn("hopper rules preview failed", e);
    } finally {
      previewing = false;
    }
  }

  function schedulePreview(delay = 150) {
    if (previewTimer) clearTimeout(previewTimer);
    previewTimer = setTimeout(recomputePreview, delay);
  }

  // -------------------------------------------------------------------
  // v3.40 Slice 82 — coverage loader
  // -------------------------------------------------------------------
  //
  // Pulled on demand when the user opens the coverage panel; refreshed
  // (debounced 400ms) on every rule edit so the bars reshape live
  // alongside the live preview chips. Server-side filtering caps the
  // sample set at [1, 1000]; the UI clamps the input to that range.

  async function refreshCoverage() {
    if (!coverageOpen) return;
    coverageLoading = true;
    coverageError = null;
    try {
      coverage = await slabHopperRuleCoverage(watchId, {
        candidateRules: rules,
        sampleLimit: coverageSampleLimit,
      });
    } catch (e) {
      coverageError = `Failed to compute coverage: ${String(e)}`;
    } finally {
      coverageLoading = false;
    }
  }

  function scheduleCoverage(delay = 400) {
    if (coverageDebounce) clearTimeout(coverageDebounce);
    coverageDebounce = setTimeout(refreshCoverage, delay);
  }

  function toggleCoverage() {
    coverageOpen = !coverageOpen;
    if (coverageOpen && coverage === null) {
      refreshCoverage();
    }
  }

  function setSampleLimit(next: number) {
    const clamped = Math.max(1, Math.min(1000, Math.round(next)));
    if (clamped === coverageSampleLimit) return;
    coverageSampleLimit = clamped;
    if (coverageOpen) scheduleCoverage(150);
  }

  /** v3.40 Slice 127 — chain-health summary derived from the
   *  in-flight coverage report. Null when no report has loaded yet
   *  (the UI hides the chip in that case). Reactive — recomputes
   *  whenever the coverage state cell changes, which means a rule
   *  edit + 400ms-debounced coverage refresh paints the new chip
   *  the moment the report lands. */
  let coverageHealth = $derived.by(() =>
    coverage ? summarizeCoverageHealth(coverage) : null,
  );

  /** v3.40 Slice 132 — diagnostic filter state for the coverage
   *  panel. The user clicks the chain-health chip (or a filter chip
   *  in the cov-filters row) to narrow the rule list to one
   *  diagnostic kind. State: `"all"` shows every rule (the default;
   *  no filter active); `"dead"` / `"shadowed"` / `"zero"` /
   *  `"healthy"` narrows to that bucket.
   *
   *  Driven through `setCoverageFilter` so all set-paths (chip
   *  click, filter chip click, Escape clear) share validation +
   *  exporter-menu dismissal. Cleared automatically when the chain
   *  has no rules (filter would be meaningless on an empty chain). */
  let coverageFilter = $state<CoverageDiagnosticFilter>("all");

  /** v3.40 Slice 132 — click target for the chain-health chip.
   *  Reactive over `coverageHealth` so a rule edit that flips the
   *  chip's kind (e.g. a freshly-shadowed rule promotes warn -> warn-
   *  shadowed) updates the click target without the chip's click
   *  handler having to re-derive it. Null disables the click. */
  let coverageHealthTarget = $derived.by(() =>
    coverageHealthClickTarget(coverageHealth),
  );

  /** v3.40 Slice 132 — the report the per-rule list actually renders.
   *  Identity transform when filter === "all" (the panel reads the
   *  raw coverage); a narrowing filter swaps in a filtered report
   *  with `fallthrough` + `total_samples` preserved so the bars
   *  beneath the per-rule rows + the fall-through synthetic row
   *  still reflect the underlying chain run. */
  let displayedCoverage = $derived.by(() => {
    if (coverage === null) return null;
    if (coverageFilter === "all") return coverage;
    return filterCoverageByDiagnostic(coverage, coverageFilter);
  });

  /** v3.40 Slice 132 — copy for the cov-filter sub-line.
   *  Renders "Showing all 6 rules" / "Showing 2 of 6 rules — dead" /
   *  "Showing 0 of 6 rules — dead" etc. via the slice-129 helper. */
  let coverageFilterSummary = $derived.by(() => {
    if (coverage === null) return "";
    return formatCoverageFilterSummary(
      coverageFilter,
      displayedCoverage?.rules.length ?? 0,
      coverage.rules.length,
    );
  });

  /** v3.40 Slice 132 — set the active diagnostic filter. Validates
   *  the input + auto-closes the export menu (the menu's text says
   *  "Export N rules" — the count is about to change). Setting the
   *  same filter twice is a no-op. */
  function setCoverageFilter(next: CoverageDiagnosticFilter) {
    if (next === coverageFilter) return;
    coverageFilter = next;
    coverageExportMenuOpen = false;
  }

  /** v3.40 Slice 132 — clear the active filter (reset to "all").
   *  Used by the Clear button + the Escape chain. */
  function clearCoverageFilter() {
    setCoverageFilter("all");
  }

  /** v3.40 Slice 132 — handle a click on the chain-health chip.
   *  Routes through coverageHealthClickTarget (slice 131) so the
   *  Svelte component never knows the priority chain — the helper
   *  owns the dead > shadowed > zero ordering. No-op when the
   *  target is null (healthy / empty / warn-only-fall-through). */
  function clickCoverageHealth() {
    if (coverageHealthTarget === null) return;
    setCoverageFilter(coverageHealthTarget);
  }

  // -------------------------------------------------------------------
  // v3.40 Slice 137 — dead-rule fix-it action
  // -------------------------------------------------------------------
  //
  // Round 28's demo-able payoff. The chain-health chip + diagnostic
  // filter row (slice 132) lets a user see "2 dead rules" and drill
  // into which 2; this slice closes the loop with "OK, fix it for
  // me" — one click reorders the dead rule to the position that
  // would let it fire.
  //
  // Two surfaces:
  //   1. "Fix it" pill INLINE on each dead rule's chip (cov-row.dead)
  //      — primary affordance, opens the confirm popover anchored to
  //      the dead row itself.
  //   2. Confirm popover with the formatted proposal copy + the
  //      confidence-tier subline + an explicit Apply button. Esc
  //      / outside click / Apply / Cancel all dismiss.
  //
  // Apply is OPTIMISTIC: the chain is reordered locally via
  // applyReorderProposal, then persisted through the existing
  // slabHopperSetRules path (the same path manual moveUp/moveDown
  // uses). On failure we roll the chain back + surface the error in
  // the errorMsg cell. The coverage panel auto-refreshes via the
  // existing scheduleSave -> scheduleCoverage chain, so the dead
  // row's chip will recompute (and likely disappear) on the next
  // 600ms-debounced refresh.
  //
  // Toasts share the cov-export-toast surface — one fade-in cell for
  // any in-panel async confirmation — and follow the same 4-second
  // dwell as the export toasts.

  /** $derived list of reorder proposals for the current chain +
   *  coverage. Reactive — when the user manually reorders a rule
   *  (moveUp/moveDown) the planner re-runs against the new chain
   *  + the in-flight coverage report. Empty when no coverage loaded
   *  or no dead rules. */
  let reorderProposals = $derived.by(() => {
    if (coverage === null) return [] as ReorderProposal[];
    return planDeadRuleReorder(rules, coverage);
  });

  /** Quick-lookup map: dead row index -> proposal. Lets the per-row
   *  chip render the fix-it pill without a per-iteration find(). */
  let proposalByRuleIndex = $derived.by(() => {
    const map = new Map<number, ReorderProposal>();
    for (const p of reorderProposals) {
      map.set(p.rule_index, p);
    }
    return map;
  });

  /** Index of the dead rule whose fix-it confirm popover is currently
   *  open. Null when no popover is showing. Mutually exclusive — at
   *  most one fix-it popover at a time (clicking a second pill closes
   *  the first). */
  let openFixIt = $state<number | null>(null);

  /** Toast string + busy gate shared across the fix-it path. The
   *  toast surface piggybacks on the existing cov-export-toast cell
   *  so the panel has ONE in-panel async confirmation surface. */
  let fixItBusy = $state(false);

  // -------------------------------------------------------------------
  // v3.40 Slice 142 — batch fix-it (Fix all dead rules)
  // -------------------------------------------------------------------
  //
  // Round 29's demo-able payoff. Round 28 shipped per-row "Fix it"
  // pills that fix ONE dead rule per click; this slice surfaces the
  // batch path — one click applies every planner proposal in
  // sequence via the slice-138 applier. A user with three dead
  // rules sees a "Fix all (3)" button next to the chain-health
  // chip and lands all three fixes in one motion.
  //
  // Color treatment: the button paints with the WORST-tier color
  // (slice 141 worstReorderConfidence) — a mixed batch with even
  // one low-confidence proposal renders muted, so the user is
  // informed before clicking.
  //
  // Confirm popover: anchored to the button, shows the batch
  // summary (describeProposalBatch — "3 fixes — 1 high, 2 medium"),
  // a per-row preview list (each proposal's formatReorderProposal
  // copy + confidence-tier subline), and Apply/Cancel buttons.
  // Optimistic apply: applyReorderProposalsBatch reorders the
  // chain locally, then slabHopperSetRules persists through the
  // same path manual moves use. On failure the chain rolls back
  // + the error lands in errorMsg. Outcome toast uses the shared
  // cov-export-toast surface; copy is summarizeBatchReorderOutcome
  // ("Fixed 3 rules — recovered 12 matches" / partial / nothing).
  //
  // Skipped proposals (RuleNotFound / AlreadyEarlier — possible
  // only if the chain drifted between planner and applier) are
  // surfaced in the toast count + a console.info breakdown for
  // the user to audit.

  /** Whether the Fix-all confirm popover is open. */
  let openFixAll = $state(false);

  /** Open the Fix-all confirm popover. Auto-closes the per-row
   *  fix-it popover + drilldown + Export menu (Fix-all is a NEW
   *  most-recently-opened overlay; the Escape chain unwinds it
   *  FIRST). Re-opening toggles off. */
  function openFixAllPopover() {
    if (openFixAll) {
      openFixAll = false;
      return;
    }
    openFixIt = null;
    coverageExportMenuOpen = false;
    closeDrilldown();
    openFixAll = true;
  }

  /** Close the Fix-all popover. Idempotent. */
  function closeFixAllPopover() {
    openFixAll = false;
  }

  /** Apply every reorder proposal in the current batch
   *  optimistically. Persists via the same slabHopperSetRules
   *  path manual moves use; on failure the chain rolls back + the
   *  error lands in errorMsg.
   *
   *  The toast renders summarizeBatchReorderOutcome
   *  ("Fixed 3 rules — recovered 12 matches" / partial / nothing).
   *  Skipped proposals (RuleNotFound / AlreadyEarlier from a
   *  drifted chain) are surfaced in the toast count; the per-row
   *  reason breakdown logs to console.info for audit. */
  async function applyFixAll() {
    if (fixItBusy) return;
    if (reorderProposals.length === 0) return;
    const prev = rules;
    const outcome = applyReorderProposalsBatch(rules, reorderProposals);
    if (outcome.applied.length === 0) {
      // Nothing landed — surface the skipped count in a toast
      // rather than persist a no-op.
      openFixAll = false;
      coverageExportToast = summarizeBatchReorderOutcome(outcome);
      if (coverageExportToastTimer) clearTimeout(coverageExportToastTimer);
      coverageExportToastTimer = setTimeout(() => {
        coverageExportToast = null;
      }, 4_000);
      return;
    }
    fixItBusy = true;
    openFixAll = false;
    rules = outcome.rules;
    // Slice 147 — stash the pre-apply snapshot for the undo button.
    // The label discriminates fix-all vs fix-it in the staleness
    // tooltip ("3 rules added since fix-all").
    stashUndoSnapshot(prev, outcome.rules, "fix-all");
    try {
      await slabHopperSetRules(watchId, outcome.rules);
      savedAt = Date.now();
      // Trigger the same coverage refresh that scheduleSave would —
      // the dead rows should disappear on the next 600ms tick.
      schedulePreview();
      scheduleCoverage();
      // Share the cov-export-toast surface — one in-panel async
      // confirmation cell.
      coverageExportToast = summarizeBatchReorderOutcome(outcome);
      if (coverageExportToastTimer) clearTimeout(coverageExportToastTimer);
      coverageExportToastTimer = setTimeout(() => {
        coverageExportToast = null;
        // Slice 152 — undo ring dwells with the toast. Unclicked
        // entries fall off when the user moves on.
        undoRing = [];
      }, 4_000);
      // Surface per-skipped-proposal reasons via console.info so a
      // power user with the devtools open can audit a partial batch.
      if (outcome.skipped.length > 0) {
        for (const s of outcome.skipped) {
          // eslint-disable-next-line no-console
          console.info(
            `[hopper fix-all] skipped #${s.input_index + 1} (${s.proposal.rule_name || "unnamed"}): ${describeSkipReason(s.reason)}`,
          );
        }
      }
    } catch (e) {
      rules = prev;
      errorMsg = `Fix-all failed: ${String(e)}`;
    } finally {
      fixItBusy = false;
    }
  }

  /** $derived worst-tier color for the Fix-all button — paints with
   *  the most conservative tier present in the batch. Null when
   *  there are no proposals (button hidden). */
  let fixAllConfidence = $derived.by(() => worstReorderConfidence(reorderProposals));

  /** $derived breakdown copy for the Fix-all popover header — e.g.
   *  "3 fixes — 1 high, 2 medium". Empty string when no proposals
   *  (the button is hidden in that case so this is unused, but
   *  defined as empty for type stability). */
  let fixAllBreakdown = $derived.by(() => describeProposalBatch(reorderProposals));

  // -------------------------------------------------------------------
  // v3.40 Slice 147 — Undo for fix-it / fix-all (round-30)
  // -------------------------------------------------------------------
  //
  // Round 29 closed the "fix one / fix all" loop but left users
  // without a graceful retreat. A paralegal who clicked "Fix all"
  // and immediately realised the chain was better in its prior
  // order had to manually re-drag every moved rule back — exactly
  // the friction the batch button was supposed to eliminate.
  //
  // Slice 147 surfaces an Undo button INLINE on the cov-export-toast
  // surface that piggybacks on the existing 4s toast dwell. While
  // the toast is visible, an "Undo · Move N rules back" button
  // appears alongside the success copy; clicking it captures the
  // current chain, reverts to the snapshot stashed by the apply,
  // and persists via the same slabHopperSetRules path.
  //
  // Staleness gate (slice 146): if the user manually added/removed/
  // renamed a rule between apply and undo, the button renders as a
  // disabled "Undo unavailable — N rules added since fix-all" badge
  // with a tooltip explaining why. Pure-permutation drift is fine
  // (manual moves are reversed alongside the fix); add/remove/rename
  // would silently drop the new rule and we refuse.

  // -------------------------------------------------------------------
  // v3.40 Slice 152 — Undo RING for fix-it / fix-all (round-31)
  // -------------------------------------------------------------------
  //
  // Round 30 (slice 147) shipped a SINGLE-ENTRY undo: any subsequent
  // fix-it / fix-all overwrote the stashed snapshot, so a paralegal
  // who did "fix-it on Tax, then fix-all on the rest, then realised
  // the original order was better" could only undo ONCE. Round 31
  // promotes that single entry to a bounded RING (capacity
  // UNDO_RING_CAPACITY, currently 5) so the user can CASCADE undos.
  //
  // State model:
  //   undoRing: ReorderUndoEntry[] — newest at the end. Push on every
  //     apply (oldest evicted at capacity); pop on every successful
  //     undo (the next-newest entry becomes the active target on the
  //     next render).
  //   undoSelection: $derived — selectActiveUndo(undoRing, rules).
  //     Walks newest -> oldest computing live status; surfaces the
  //     first ready entry as the button target. Counters expose
  //     ring health.
  //
  // The cascade UX preserves the toast surface across consecutive
  // undos. When an undo succeeds AND the ring has more entries,
  // the toast copy refreshes ("Reverted 3 rules · 2 undo steps
  // remaining") and the 4s timer restarts so the user can chain
  // clicks. The toast clears AND the ring drains together only
  // when (a) the toast naturally fades (user didn't click within
  // 4s), or (b) an undo drained the ring fully.

  /** The undo ring — newest entry at the end. Stashed by
   *  `stashUndoSnapshot` (called from applyFixIt / applyFixAll) and
   *  popped by `applyUndo`. Capped at UNDO_RING_CAPACITY via the
   *  pure-data trimmer (slice 151) so old entries silently fall off
   *  when the user does more than 5 reorders without undoing. */
  let undoRing = $state<ReorderUndoEntry[]>([]);

  /** $derived selection from the ring against the live chain. The
   *  bridge walker (slice 151) picks the newest ready entry as
   *  the active target; counters expose how many ready vs stale
   *  entries the ring holds. Recomputes reactively over every
   *  rule mutation. */
  let undoSelection = $derived.by(() => selectActiveUndo(undoRing, rules));

  /** $derived live undo status for the active entry. Null when the
   *  ring is empty (the button doesn't render). Kept under its
   *  round-30 name so the existing template + applyUndo path stays
   *  stable. */
  let undoStatus = $derived.by(() => undoSelection.active?.status ?? null);

  /** $derived button copy from the live status. Empty string when
   *  there's no active entry. */
  let undoLabel = $derived.by(() => {
    if (undoStatus === null) return "";
    return describeUndoStatus(undoStatus);
  });

  /** $derived "Step N of M" counter copy for the ring chip. Empty
   *  string when the ring has 0 or 1 entries (a single entry IS
   *  the round-30 surface; no chip needed). The numerator is
   *  newest-first (Step 1 = newest), so the user reads it as "I
   *  can chain 1 more undo" / "I can chain 4 more undos". */
  let undoStepChip = $derived.by(() => {
    const total = undoSelection.totalEntries;
    if (total < 2) return "";
    const active = undoSelection.active;
    if (active === null) return "";
    // Active entry index is in oldest-first order; convert to
    // newest-first 1-based step number for human reading.
    const step = total - active.index;
    return `Step ${step} of ${total}`;
  });

  /** Busy gate for the undo apply — prevents a second click while
   *  the persist round-trip is in flight. */
  let undoBusy = $state(false);

  /** Apply the undo: revert the chain to the snapshot of the active
   *  ring entry. Optimistic: the chain updates locally first, then
   *  slabHopperSetRules persists. On failure the chain rolls back
   *  AND the entry stays in the ring so the user can retry. On
   *  success the entry is popped; if the ring still has entries,
   *  the toast copy + 4s dwell refreshes so the user can cascade
   *  undos. If the ring fully drains, the toast fades normally. */
  async function applyUndo() {
    if (undoBusy) return;
    if (undoSelection.active === null) return;
    if (undoStatus === null || undoStatus.kind !== "ready") return;
    const active = undoSelection.active;
    const prev = rules;
    const snapshot = active.entry.snapshot;
    undoBusy = true;
    rules = snapshot.slice();
    try {
      await slabHopperSetRules(watchId, snapshot);
      savedAt = Date.now();
      schedulePreview();
      scheduleCoverage();
      // Pop the active entry — if it was the newest ready entry
      // (the common case), popUndoEntry removes it cleanly. If
      // selectActiveUndo had surfaced an older entry (because newer
      // ones were stale), the pop still removes the NEWEST entry
      // in the array — we trim stale-newer along with the
      // ready-older they were skipped over. This matches the
      // intuitive cascade: "undo the action I just reverted" =
      // "drop the newest entry the ring has been carrying for
      // me". A future round could promote this to a positional
      // splice if we ever want to preserve stale-older history
      // across a cascade, but the simpler popNewest is the right
      // default for the round-31 surface.
      undoRing = popUndoEntry(undoRing).remaining;
      const movedCount = undoStatus.effect.moved.length;
      const ruleNoun = movedCount === 1 ? "rule" : "rules";
      // Cascade UX: surface remaining-steps count when the ring is
      // not yet drained, so the user knows another undo is queued
      // and ready to click.
      const remainingSteps = undoRing.length;
      if (remainingSteps > 0) {
        const stepNoun = remainingSteps === 1 ? "step" : "steps";
        coverageExportToast = `Reverted ${movedCount} ${ruleNoun} · ${remainingSteps} undo ${stepNoun} remaining`;
      } else {
        coverageExportToast = `Reverted ${movedCount} ${ruleNoun}`;
      }
      // Refresh the 4s dwell so the next undo button has a full
      // window. When the cascade ends (ring drained), the timer
      // still fires and clears the toast cleanly.
      if (coverageExportToastTimer) clearTimeout(coverageExportToastTimer);
      coverageExportToastTimer = setTimeout(() => {
        coverageExportToast = null;
        // Drain anything the user didn't click — keeps the ring
        // tight and avoids stale snapshots accumulating across
        // long sessions.
        undoRing = [];
      }, 4_000);
    } catch (e) {
      rules = prev;
      errorMsg = `Undo failed: ${String(e)}`;
    } finally {
      undoBusy = false;
    }
  }

  /** Snapshot helper called from applyFixIt / applyFixAll right
   *  before the optimistic chain update. Pushes the entry into the
   *  ring, trimming the oldest when at capacity. The pure-data
   *  pushUndoEntry (slice 151) returns a fresh array; we assign
   *  back so Svelte's reactivity picks up the change. */
  function stashUndoSnapshot(before: Rule[], after: Rule[], label: string) {
    const entry = captureUndoEntry(before, after, label);
    undoRing = pushUndoEntry(undoRing, entry, UNDO_RING_CAPACITY);
  }

  // -------------------------------------------------------------------
  // Slice 157 — Cascade-jump popover (round-32)
  // -------------------------------------------------------------------
  //
  // Round 31 (slice 152) shipped a "Step N of M" counter chip that
  // showed how many cascading undos were queued. The cascade button
  // always targeted the NEWEST entry — a user with a 5-entry ring
  // who wanted to revert to the snapshot from 4 clicks ago had to
  // click Undo four times. Round 32 promotes that chip into a
  // CLICKABLE button that opens a popover listing per-entry rows
  // (label / relative timestamp / live status / "Jump here" button)
  // so the user can skip directly to any entry in one click.
  //
  // The popover is rendered as an absolute-positioned panel anchored
  // beneath the cov-undo-chip button. Per-row:
  //   - active target row (the newest ready entry): renders the
  //     current undoLabel as static copy with a "Active target —
  //     use the cascade button" hint.
  //   - older ready rows: render the slice-154 plan copy
  //     ("Skip 3 reverts to jump back to fix-it: Tax") as the
  //     button's title/aria + a "Jump here" affordance.
  //   - stale rows: render the live stale-reason as a disabled
  //     "Unavailable — N rules added since fix-all" badge.
  //   - noop rows: render disabled "Already matches current chain"
  //     (rare; the snapshot is the same as the live chain).
  //
  // Opening the popover dismisses the Fix-all + Fix-it + Export-menu
  // overlays (it's a new most-recently-opened overlay; the Escape
  // chain unwinds it FIRST among them). The popover closes on:
  //   - Escape (handled in the existing onWindowKeydown chain)
  //   - successful jump (the ring trims; the popover would re-render
  //     with the new newest as active, but we close it explicitly to
  //     let the toast surface the result)
  //   - ring drain (slice 152's toast-fade or undo-drain branches
  //     null undoRing; the popover hides since undoStepChip empties)
  //   - clicking the chip again (toggle semantics matching openFixIt)

  /** Cascade-jump popover open/closed state. Toggled by the
   *  cov-undo-chip button. Closes automatically when the ring
   *  drains (no entries to surface) or on Escape. */
  let undoPopoverOpen = $state(false);

  /** Busy gate for jump-apply — prevents a second click while the
   *  persist round-trip is in flight. Independent from undoBusy
   *  so a user couldn't queue a jump AND a cascade simultaneously. */
  let undoJumpBusy = $state(false);

  /** Toggle the cascade-jump popover. Closes other overlays the
   *  same way openFixItPopover does (popover is a new most-
   *  recently-opened overlay; Escape unwinds it first). Re-opening
   *  on the same chip toggles off. */
  function toggleUndoPopover() {
    if (undoPopoverOpen) {
      undoPopoverOpen = false;
      return;
    }
    coverageExportMenuOpen = false;
    closeFixItPopover();
    closeFixAllPopover();
    closeDrilldown();
    undoPopoverOpen = true;
  }

  /** Close the cascade-jump popover. Idempotent. */
  function closeUndoPopover() {
    undoPopoverOpen = false;
  }

  /** Apply a jump-to-index against the live ring + chain.
   *
   *  Algorithm:
   *    1. Compute the plan via slice 154 (validates index).
   *    2. If invalid -> noop (popover row should never call this).
   *    3. Optimistic: ring trims locally + chain reverts to the
   *       target snapshot, then slabHopperSetRules persists.
   *    4. On failure: rollback both ring AND chain; surface
   *       errorMsg; popover stays open so the user can retry.
   *    5. On success: pop the toast copy + refresh the 4s dwell
   *       timer (same lifecycle as slice 152's applyUndo so chain
   *       cascades + jumps share one toast surface). Close the
   *       popover so the result is visible. */
  async function applyUndoJump(targetIndex: number) {
    if (undoJumpBusy) return;
    const summaries = summarizeRingForJump(undoRing);
    const plan = computeUndoJumpPlan(summaries, targetIndex);
    if (!canApplyUndoJump(plan)) return;
    const trim = jumpToUndoEntry(undoRing, targetIndex);
    if (!trim.is_valid || trim.target === null) return;
    const prev = rules;
    const prevRing = undoRing;
    const snapshot = trim.target.snapshot;
    const targetLabel = trim.target.label;
    const droppedCount = trim.dropped;
    undoJumpBusy = true;
    rules = snapshot.slice();
    undoRing = trim.ring;
    try {
      await slabHopperSetRules(watchId, snapshot);
      savedAt = Date.now();
      schedulePreview();
      scheduleCoverage();
      // After a successful jump the target entry is now the newest
      // entry in the ring. Pop it too so the cascade button doesn't
      // surface a stale "Undo · Move 0 rules back" for the entry
      // we just landed on. Matches slice 152's applyUndo semantics
      // (popping AFTER the apply) so cascade + jump share toast
      // copy lifecycle.
      undoRing = popUndoEntry(undoRing).remaining;
      // Toast copy reads: "Jumped past N reverts to <label>" so the
      // user knows the depth of the jump + the action they landed
      // on. When the ring drained fully, omit the trailing
      // "remaining" suffix.
      const revertNoun = droppedCount === 1 ? "revert" : "reverts";
      const remainingSteps = undoRing.length;
      if (remainingSteps > 0) {
        const stepNoun = remainingSteps === 1 ? "step" : "steps";
        coverageExportToast = `Jumped past ${droppedCount} ${revertNoun} to ${targetLabel} · ${remainingSteps} undo ${stepNoun} remaining`;
      } else {
        coverageExportToast = `Jumped past ${droppedCount} ${revertNoun} to ${targetLabel}`;
      }
      // Refresh the dwell so the toast stays visible long enough
      // for the user to absorb the jump result before fading.
      if (coverageExportToastTimer) clearTimeout(coverageExportToastTimer);
      coverageExportToastTimer = setTimeout(() => {
        coverageExportToast = null;
        undoRing = [];
      }, 4_000);
      // Close the popover so the toast is unobstructed. The user
      // can re-open it for the next jump.
      undoPopoverOpen = false;
    } catch (e) {
      rules = prev;
      undoRing = prevRing;
      errorMsg = `Jump failed: ${String(e)}`;
    } finally {
      undoJumpBusy = false;
    }
  }

  // Slice 159 (round-33) extracted `formatRelativeAge` to
  // `formatJumpableRowAge` in `$lib/hopper` and reads it via the
  // builder's pre-computed `row.ageCopy`. The local copy was
  // removed in slice 160; the popover template now uses
  // `jumpableRows` directly.

  /** $effect: auto-close the cascade-jump popover when the ring
   *  drains. Avoids leaving a phantom open popover after the toast
   *  fades / a cascade undo empties the ring / an explicit clear.
   *  Reading undoRing.length triggers reactive close when the ring
   *  flips to empty. */
  $effect(() => {
    if (undoRing.length === 0 && undoPopoverOpen) {
      undoPopoverOpen = false;
    }
  });

  // -------------------------------------------------------------------
  // Slice 160 — Keyboard shortcuts for cascade-undo + jump popover
  // (round-33)
  // -------------------------------------------------------------------
  //
  // Round 32 (slice 157) shipped the cascade-jump popover but every
  // gesture required the mouse — a paralegal editing a 30-rule chain
  // reached for Cmd-Z and got the browser's text-input undo. Slice
  // 160 wires the slice-158 resolver into the existing onWindowKeydown
  // chain so:
  //   - Cmd-Z / Ctrl-Z fires the cascade Undo button (same as
  //     clicking the inline toast button).
  //   - Cmd-Shift-Z / Ctrl-Shift-Z opens the cascade-jump popover
  //     (or closes it on a second press), giving the user a
  //     keyboard-only path to the per-step jump UI.
  //   - When the popover is OPEN, Cmd-Shift-Z jumps directly to the
  //     oldest ready entry as a power-user accelerator.
  //   - ArrowUp / ArrowDown walk focus between focusable rows
  //     (slice 159's nextFocusableJumpIndex skips active-target /
  //     stale / noop rows).
  //   - Enter / Space activates the currently focused Jump-here
  //     button.
  //
  // The slice-158 resolver is platform-aware (Cmd on macOS via
  // metaKey; Ctrl elsewhere via ctrlKey). slice-159's buildJumpableRows
  // + nextFocusableJumpIndex provide the per-row + focus data.

  /** Detected platform for shortcut display + dispatch. Computed
   *  once at module load — navigator.platform doesn't change at
   *  runtime. */
  const undoShortcutPlatform: UndoShortcutPlatform =
    detectUndoShortcutPlatform(
      typeof navigator !== "undefined" ? navigator.platform : "",
    );

  /** $derived renderable rows for the cascade-jump popover. Slice
   *  159's buildJumpableRows lifts the per-row derivation out of
   *  the template so the keyboard walker (focusedJumpRowIndex) can
   *  ask "what's the next focusable row index" without re-deriving
   *  status per row. Recomputes reactively over ring + rule
   *  mutations.
   *
   *  Note: passing Date.now() here means age copy doesn't tick
   *  every second; rows are rebuilt only on ring / chain change.
   *  That's fine for the UI — a 4s toast dwell means the user
   *  rarely sees the same popover for more than one age tick. */
  let jumpableRows = $derived.by(() => buildJumpableRows(undoRing, rules));

  /** $derived count of focusable rows for the popover header copy
   *  ("N jumpable steps") and the keyboard hint. */
  let focusableJumpCount = $derived.by(() => countFocusableJumpRows(jumpableRows));

  /** Currently keyboard-focused row index (into the ring's
   *  oldest-first layout). Null when no row has been focused via
   *  the keyboard. Reset when the popover closes so a re-open
   *  starts focusless again. */
  let focusedJumpRowIndex = $state<number | null>(null);

  /** Map of `bind:this` refs for the Jump-here buttons — keyed by
   *  ring index so the keyboard handler can call .focus() on the
   *  right element. Cleared when the popover closes. */
  let jumpRowButtons = $state<Record<number, HTMLButtonElement | null>>({});

  /** Move keyboard focus to the row at `ringIndex`. Updates the
   *  $state index AND calls .focus() on the DOM element so the
   *  visible focus ring follows. Silently no-ops when the button
   *  isn't yet mounted (the popover just opened; the buttons
   *  haven't rendered yet — the $effect on undoPopoverOpen retries
   *  on next tick). */
  function focusJumpRow(ringIndex: number) {
    focusedJumpRowIndex = ringIndex;
    const btn = jumpRowButtons[ringIndex];
    if (btn) btn.focus();
  }

  /** Walk focus forward / reverse using slice 159's walker. */
  function walkJumpFocus(direction: "forward" | "reverse") {
    const next = nextFocusableJumpIndex(jumpableRows, focusedJumpRowIndex, direction);
    if (next !== null) focusJumpRow(next);
  }

  /** Activate the currently focused row's "Jump here" button.
   *  Falls back to the first focusable row when nothing is focused
   *  (e.g. user opened the popover via Cmd-Shift-Z then pressed
   *  Enter without arrow-key-walking first). */
  function activateFocusedJump() {
    let target = focusedJumpRowIndex;
    if (target === null) {
      target = nextFocusableJumpIndex(jumpableRows, null, "forward");
    }
    if (target !== null) void applyUndoJump(target);
  }

  /** Jump directly to the oldest READY entry — the power-user
   *  accelerator for Cmd-Shift-Z while the popover is already
   *  open. Walks forward from null (returns the OLDEST focusable
   *  row, which sits at the bottom of the newest-first visual
   *  layout). */
  function jumpToOldestReady() {
    const target = nextFocusableJumpIndex(jumpableRows, null, "forward");
    if (target !== null) void applyUndoJump(target);
  }

  /** Auto-focus the first focusable row when the popover opens via
   *  keyboard. Skipped when the popover opens via mouse (the click
   *  itself doesn't set focusedJumpRowIndex; the first ArrowDown /
   *  ArrowUp picks the right row). */
  $effect(() => {
    if (!undoPopoverOpen) {
      focusedJumpRowIndex = null;
      jumpRowButtons = {};
    }
  });

  // -------------------------------------------------------------------
  // Slice 162 — Relative/Absolute timestamp toggle + ring-health header
  // (round-33)
  // -------------------------------------------------------------------
  //
  // Round 32 (slice 157) shipped relative-only timestamps in the
  // cascade-jump popover ("12s ago" / "3m ago"). That's great for a
  // fresh undo cycle but useless for cross-session audit — a user
  // who closed the panel and reopened it sees "3h ago" but doesn't
  // know if that was last lunch or yesterday morning.
  //
  // Slice 162 wires slice 161's helpers into the UI:
  //   - A two-state toggle in the popover header lets the user pick
  //     Relative / Absolute. The chosen mode persists across
  //     re-opens via localStorage.
  //   - A ring-health summary line shows at a glance how many of
  //     the queued steps are jumpable (vs stale / unchanged) so
  //     the user doesn't have to scan the rows to understand
  //     ring state.

  /** localStorage key for the timestamp-mode preference. Scoped
   *  per-watch would be overkill (the preference is about display
   *  vocabulary, not chain content); a single global key keeps the
   *  toggle stable across watch switches. */
  const CAPTURE_TIMESTAMP_MODE_KEY = "slab.hopper.cascadeJump.timestampMode";

  /** Load the persisted timestamp mode from localStorage. Defensive
   *  against missing-DOM / corrupted-value scenarios — invalid
   *  values fall back to "relative" (the round-32 default). */
  function loadCaptureTimestampMode(): CaptureTimestampMode {
    if (typeof localStorage === "undefined") return "relative";
    try {
      const raw = localStorage.getItem(CAPTURE_TIMESTAMP_MODE_KEY);
      if (raw === "absolute") return "absolute";
      return "relative";
    } catch {
      return "relative";
    }
  }

  /** Persist the chosen mode to localStorage. Silently swallows
   *  storage exceptions (private-mode browsers / quota exceeded)
   *  so the UI never throws on a preference write. */
  function persistCaptureTimestampMode(mode: CaptureTimestampMode) {
    if (typeof localStorage === "undefined") return;
    try {
      localStorage.setItem(CAPTURE_TIMESTAMP_MODE_KEY, mode);
    } catch {
      // Storage unavailable — preference holds in-memory for this
      // session only. The popover still works.
    }
  }

  /** The active timestamp display mode for the cascade-jump popover.
   *  Loaded from localStorage at init; persisted on every toggle. */
  let captureTimestampMode = $state<CaptureTimestampMode>(loadCaptureTimestampMode());

  /** Toggle the timestamp mode and persist the new value. */
  function toggleCaptureMode() {
    const next = toggleCaptureTimestampMode(captureTimestampMode);
    captureTimestampMode = next;
    persistCaptureTimestampMode(next);
  }

  /** $derived ring-health summary from slice 159's jumpableRows.
   *  Feeds the popover header copy + the audit log surface. */
  let ringHealthSummary = $derived.by(() => summarizeRingHealth(jumpableRows));

  /** $derived header copy from the ring health summary. */
  let ringHealthCopy = $derived.by(() => describeRingHealth(ringHealthSummary));

  /** Open the fix-it confirm popover for a given dead rule index.
   *  Auto-closes the drilldown popover + coverage Export menu (the
   *  fix-it popover is a SECOND most-recently-opened overlay; the
   *  Escape chain unwinds it FIRST). Re-opening on the same row
   *  toggles the popover off. */
  function openFixItPopover(ruleIndex: number) {
    if (openFixIt === ruleIndex) {
      openFixIt = null;
      return;
    }
    coverageExportMenuOpen = false;
    closeDrilldown();
    openFixIt = ruleIndex;
  }

  /** Close the fix-it popover. Idempotent. */
  function closeFixItPopover() {
    openFixIt = null;
  }

  /** Apply a reorder proposal optimistically. Persists via the
   *  same slabHopperSetRules path manual moves use; on failure the
   *  chain rolls back + the error lands in errorMsg.
   *
   *  The toast renders the formatted proposal copy (e.g. "Move 'Tax'
   *  before 'Catch-all' to recover 3 matches") so the user has an
   *  audit trail of what just landed; it dwells 4s then fades out. */
  async function applyFixIt(proposal: ReorderProposal) {
    if (fixItBusy) return;
    const prev = rules;
    const next = applyReorderProposal(rules, proposal);
    if (next === rules) {
      // No-op (out-of-range / target>=rule_index) — close the popover
      // silently rather than show a useless toast.
      openFixIt = null;
      return;
    }
    fixItBusy = true;
    openFixIt = null;
    rules = next;
    // Slice 147 — stash the pre-apply snapshot for the undo button.
    // Label is "fix-it: <rule name>" so the staleness tooltip says
    // "1 rule added since fix-it: Tax".
    stashUndoSnapshot(prev, next, `fix-it: ${proposal.rule_name || `#${proposal.rule_index + 1}`}`);
    try {
      await slabHopperSetRules(watchId, next);
      savedAt = Date.now();
      // Trigger the same coverage refresh that scheduleSave would —
      // the dead row should disappear on the next 600ms tick.
      schedulePreview();
      scheduleCoverage();
      // Share the cov-export-toast surface — one in-panel async
      // confirmation cell.
      coverageExportToast = `Fix applied — ${formatReorderProposal(proposal)}`;
      if (coverageExportToastTimer) clearTimeout(coverageExportToastTimer);
      coverageExportToastTimer = setTimeout(() => {
        coverageExportToast = null;
        // Slice 152 — undo ring dwells with the toast.
        undoRing = [];
      }, 4_000);
    } catch (e) {
      rules = prev;
      errorMsg = `Fix-it failed: ${String(e)}`;
    } finally {
      fixItBusy = false;
    }
  }

  // -------------------------------------------------------------------
  // v3.40 Slice 86 — sample drilldown
  // -------------------------------------------------------------------
  //
  // Click a coverage row to fetch the files in its bucket. Loader
  // shares wire semantics with `refreshCoverage` (same candidate
  // rules, same sample_limit) so the drilldown evaluates the EXACT
  // same chain + samples the coverage counted. Auto-refreshes when
  // the rule set changes (via `scheduleSave`) so the user sees the
  // bucket reshape live alongside the bars above.

  async function openDrilldown(bucket: SampleBucket) {
    // Toggle off if clicking the already-open bucket — matches the
    // Notion-style "click row, then click again to close" pattern.
    if (openBucket && sampleBucketEquals(openBucket, bucket)) {
      closeDrilldown();
      return;
    }
    openBucket = bucket;
    await refreshDrilldown();
  }

  async function refreshDrilldown() {
    if (openBucket === null) return;
    drilldownLoading = true;
    drilldownError = null;
    try {
      drilldown = await slabHopperSampleDrilldown(watchId, openBucket, {
        candidateRules: rules,
        sampleLimit: coverageSampleLimit,
        previewCap: drilldownPreviewCap,
      });
    } catch (e) {
      drilldownError = `Failed to load drilldown: ${String(e)}`;
      drilldown = null;
    } finally {
      drilldownLoading = false;
    }
  }

  function closeDrilldown() {
    openBucket = null;
    drilldown = null;
    drilldownError = null;
  }

  function setDrilldownPreviewCap(next: number) {
    const clamped = Math.max(1, Math.min(1000, Math.round(next)));
    if (clamped === drilldownPreviewCap) return;
    drilldownPreviewCap = clamped;
    if (openBucket !== null) refreshDrilldown();
  }

  // ─── Slice 91 / 96 — drilldown CSV+JSON export handler ──────────────
  //
  // Wires the popover's "Export CSV" + "Export JSON" buttons. Resolves
  // the suggested filename via the slice-90/95 helper (passing the
  // requested `ext`), opens the native save-as dialog, ships the
  // in-state drilldown + the current rule-name array to the slice-89
  // (CSV) / slice-94 (JSON) command, then shows a 4s success toast.
  // Cancellation (user dismisses the dialog) is a clean no-op — the
  // toast doesn't fire and `drilldownExporting` resets in the finally.
  //
  // Both formats share the same `drilldownExporting` gate, the same
  // toast cell, and the same in-state-snapshot semantics — the only
  // diffs are the suggested filename's suffix, the save dialog's
  // filter, and which Tauri command runs the write. Keeping the
  // dispatch in ONE function means a future audit-export change
  // (e.g. logging exports to a per-watch audit trail) lands once
  // and applies to both formats.
  //
  // We pass the LOADED drilldown verbatim (not re-fetched) so the
  // export matches exactly what the popover is currently rendering —
  // a background rule edit can't sneak in a different bucket between
  // "click Export" and "click Save".

  async function exportDrilldown(format: "csv" | "json") {
    if (drilldown === null || openBucket === null) return;
    if (drilldownExporting) return;
    drilldownExporting = true;
    drilldownExportToast = null;
    try {
      const ruleNames = rules.map((r) => r.name);
      const defaultPath = suggestDrilldownExportFilename(openBucket, ruleNames, {
        watchId,
        ext: format,
      });
      const filterName = format === "csv" ? "CSV" : "JSON";
      const title =
        format === "csv"
          ? "Export drilldown as CSV"
          : "Export drilldown as JSON";
      const target = await saveDialog({
        defaultPath,
        filters: [{ name: filterName, extensions: [format] }],
        title,
      });
      if (!target) return; // user cancelled
      const bytes =
        format === "csv"
          ? await slabHopperExportDrilldownCsv(drilldown, ruleNames, target)
          : await slabHopperExportDrilldownJson(drilldown, ruleNames, target);
      const fileCount = drilldown.samples.length;
      drilldownExportToast =
        `Exported ${fileCount} ${fileCount === 1 ? "file" : "files"}` +
        ` as ${filterName} (${formatBytes(bytes)})`;
      if (drilldownExportToastTimer) clearTimeout(drilldownExportToastTimer);
      drilldownExportToastTimer = setTimeout(() => {
        drilldownExportToast = null;
      }, 4000);
    } catch (e) {
      drilldownError = `Export failed: ${String(e)}`;
    } finally {
      drilldownExporting = false;
    }
  }

  /** Thin wrapper kept for the slice-91 "Export CSV" button's existing
   *  binding. Equivalent to `exportDrilldown("csv")`. */
  async function exportDrilldownCsv() {
    await exportDrilldown("csv");
  }

  /** Slice 96 - JSON variant. Same dispatch as exportDrilldownCsv but
   *  picks the slice-94 JSON command + envelope filename. */
  async function exportDrilldownJson() {
    await exportDrilldown("json");
  }

  // ─── Slice 127 — coverage CSV+JSON export handler ───────────────────
  //
  // Mirrors exportDrilldown exactly in shape: resolve the suggested
  // filename via the slice-125 helper (passing the requested `ext`),
  // open the native save-as dialog, ship the in-state coverage
  // verbatim (the LOADED report, NOT a re-fetch — same in-state-
  // snapshot semantics as the drilldown export so "click Export"
  // and "click Save" carry the SAME report a background rule edit
  // can't sneak past) to the slice-125 command, then flash a 4s
  // success toast.
  //
  // Cancellation (user dismisses the dialog) is a clean no-op — the
  // toast doesn't fire and `coverageExporting` resets in the
  // finally. Both formats share the same in-flight gate so the
  // user can't double-trigger or split the popover state.
  //
  // The Export… popover closes on a successful export so the panel
  // doesn't carry stale state; on cancellation it stays open so the
  // user can retry with the other format.

  async function exportCoverage(format: "csv" | "json") {
    if (coverage === null) return;
    if (coverageExporting) return;
    // Slice 132: the filtered view IS what gets exported — "export
    // what's visible" semantics match the existing
    // exportDrilldown behaviour (slices 91/96), and the filename
    // slug + the file's per-rule rows agree on what bucket of
    // rules they contain.
    const reportToExport = displayedCoverage ?? coverage;
    if (coverageExporting) return;
    coverageExporting = true;
    coverageExportToast = null;
    // Slice 152 — clear any pending undo ring; export toasts
    // shouldn't carry a fix-it / fix-all undo button.
    undoRing = [];
    try {
      const defaultPath = suggestCoverageExportFilename({
        watchId,
        ext: format,
        // Slice 132: pin the filter slug into the filename when a
        // narrowing filter is active. "all" omits the slot for
        // back-compat with round-26 export filenames.
        filter: coverageFilter,
      });
      const filterName = format === "csv" ? "CSV" : "JSON";
      const title =
        format === "csv"
          ? "Export coverage as CSV"
          : "Export coverage as JSON";
      const target = await saveDialog({
        defaultPath,
        filters: [{ name: filterName, extensions: [format] }],
        title,
      });
      if (!target) return; // user cancelled
      const bytes =
        format === "csv"
          ? await slabHopperExportCoverageCsv(reportToExport, target)
          : await slabHopperExportCoverageJson(reportToExport, target);
      // Count rules in the body; the fall-through synthetic row is
      // implicit (the CSV adds it, the JSON envelope carries
      // fallthrough_count). Toast reads "rules" rather than "rows"
      // so the user knows what they exported without parsing the
      // file.
      const ruleCount = reportToExport.rules.length;
      const ruleNoun = ruleCount === 1 ? "rule" : "rules";
      const filterSuffix =
        coverageFilter === "all" ? "" : ` (filtered: ${coverageFilter})`;
      coverageExportToast =
        `Exported ${ruleCount} ${ruleNoun} as ${filterName} (${formatBytes(bytes)})${filterSuffix}`;
      coverageExportMenuOpen = false;
      if (coverageExportToastTimer) clearTimeout(coverageExportToastTimer);
      coverageExportToastTimer = setTimeout(() => {
        coverageExportToast = null;
      }, 4000);
    } catch (e) {
      coverageError = `Export failed: ${String(e)}`;
    } finally {
      coverageExporting = false;
    }
  }

  /** Local KB/MB formatter for the export toast. Mirrors
   *  RecentInstallsDrawer's formatBytes shape (1 decimal place,
   *  K/M/G suffixes). Kept local because the hopper.ts formatBytes
   *  is for predicate display ("size > 1 MB") and uses a slightly
   *  different signature. */
  function formatBytes(n: number): string {
    if (n < 1024) return `${n} B`;
    if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
    if (n < 1024 * 1024 * 1024) return `${(n / (1024 * 1024)).toFixed(1)} MB`;
    return `${(n / (1024 * 1024 * 1024)).toFixed(1)} GB`;
  }

  /** Window-level Escape closes the drilldown popover. We don't
   *  install a click-outside listener — clicking elsewhere on the
   *  page is typically a deliberate navigation, and the explicit
   *  Close button is always visible inside the popover.
   *
   *  Slice 127: the coverage Export… popover is ALSO dismissed on
   *  Escape, taking priority over the drilldown popover so a user
   *  who opened both gets the most-recently-opened one closed first
   *  (Notion-style stacked-overlay chain).
   *
   *  Slice 132: the coverage filter clears LAST on Escape — after
   *  any open popover or drilldown is dismissed. A user with a
   *  filter active + an Export menu open hits Escape -> menu closes
   *  first; second Escape -> filter clears. The filter is the
   *  least-modal of the three states (it persists across rule
   *  edits), so it's the deepest stack entry.
   *
   *  Slice 137: the fix-it confirm popover dismisses BEFORE the
   *  coverage Export menu — it's a per-row anchored overlay that
   *  opened MORE recently than any chain-wide menu. Order:
   *  fix-it > coverage Export > drilldown popover > coverage
   *  filter clear. */
  function onWindowKeydown(e: KeyboardEvent) {
    // Slice 160: cascade-undo keyboard shortcuts (Cmd-Z / Cmd-Shift-Z
    // / ArrowUp / ArrowDown / Enter / Space). The resolver returns
    // "none" for anything that isn't a recognised shortcut, so the
    // event falls through to the Escape handler / the browser
    // default without interference.
    //
    // Important: only fire the cascade shortcut when the ring has
    // an active READY entry — otherwise Cmd-Z is a no-op and we
    // shouldn't intercept the browser's text-undo (which the user
    // might want for an open input). For the popover-open shortcut
    // we DO intercept even when the ring is empty (the chip wouldn't
    // render so opening the popover is harmless; but if the user
    // somehow triggered it, the toggleUndoPopover does nothing of
    // its own).
    const intent = resolveUndoShortcut(
      {
        key: e.key,
        metaKey: e.metaKey,
        ctrlKey: e.ctrlKey,
        shiftKey: e.shiftKey,
        altKey: e.altKey,
      },
      { popoverOpen: undoPopoverOpen, platform: undoShortcutPlatform },
    );
    if (intent === "cascade") {
      if (
        undoSelection.active !== null &&
        undoStatus !== null &&
        undoStatus.kind === "ready" &&
        !undoBusy
      ) {
        e.preventDefault();
        e.stopPropagation();
        void applyUndo();
        return;
      }
    } else if (intent === "open-popover") {
      // Only intercept when the chip is actually visible (ring has
      // >= 2 entries — same gate as undoStepChip rendering). Else
      // the shortcut would silently no-op and confuse the user.
      if (undoSelection.totalEntries >= 2) {
        e.preventDefault();
        e.stopPropagation();
        toggleUndoPopover();
        return;
      }
    } else if (intent === "jump-oldest") {
      if (!undoJumpBusy) {
        e.preventDefault();
        e.stopPropagation();
        jumpToOldestReady();
        return;
      }
    } else if (intent === "focus-next") {
      e.preventDefault();
      e.stopPropagation();
      walkJumpFocus("forward");
      return;
    } else if (intent === "focus-prev") {
      e.preventDefault();
      e.stopPropagation();
      walkJumpFocus("reverse");
      return;
    } else if (intent === "activate") {
      // Only intercept Enter / Space when a Jump-here button is
      // already keyboard-focused. Otherwise the user is likely
      // typing in an input and Enter / Space should fall through.
      if (focusedJumpRowIndex !== null && !undoJumpBusy) {
        e.preventDefault();
        e.stopPropagation();
        activateFocusedJump();
        return;
      }
    }

    if (e.key !== "Escape") return;
    if (undoPopoverOpen) {
      // Slice 157: the cascade-jump popover is the newest most-
      // recently-opened overlay (toggleUndoPopover dismisses fix-all
      // / fix-it / drilldown before opening). Unwind it first.
      e.stopPropagation();
      closeUndoPopover();
      return;
    }
    if (openFixAll) {
      e.stopPropagation();
      closeFixAllPopover();
      return;
    }
    if (openFixIt !== null) {
      e.stopPropagation();
      closeFixItPopover();
      return;
    }
    if (coverageExportMenuOpen) {
      e.stopPropagation();
      coverageExportMenuOpen = false;
      return;
    }
    if (openBucket !== null) {
      e.stopPropagation();
      closeDrilldown();
      return;
    }
    if (coverageFilter !== "all") {
      e.stopPropagation();
      clearCoverageFilter();
    }
  }

  // -------------------------------------------------------------------
  // Save (debounced)
  // -------------------------------------------------------------------

  function scheduleSave() {
    schedulePreview();
    scheduleCoverage();
    // If a drilldown is open, refresh it too so the bucket reshapes
    // as the user edits. Cheap (cap of 25 samples vs 100 for coverage).
    if (openBucket !== null) refreshDrilldown();
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = setTimeout(async () => {
      saving = true;
      try {
        await slabHopperSetRules(watchId, rules);
        savedAt = Date.now();
      } catch (e) {
        errorMsg = `Save failed: ${String(e)}`;
      } finally {
        saving = false;
      }
    }, 600);
  }

  // -------------------------------------------------------------------
  // Rule mutations
  // -------------------------------------------------------------------

  function addRule() {
    rules = [
      ...rules,
      {
        name: `Rule ${rules.length + 1}`,
        predicate: { kind: "filename-glob", pattern: "*.pdf" },
        action: emptyAction(),
      },
    ];
    scheduleSave();
  }

  function removeRule(i: number) {
    rules = rules.filter((_, j) => j !== i);
    scheduleSave();
  }

  function moveUp(i: number) {
    commitReorder(i, i - 1);
  }

  function moveDown(i: number) {
    commitReorder(i, i + 1);
  }

  /** Shared reorder commit path for the up/down buttons (slice 167),
   *  drag-drop (slice 166), and Alt+Arrow keyboard (slice 167). Uses
   *  the slice-163 primitive so the no-op guard, the persistence
   *  round-trip, and the aria-live announcement live in ONE place.
   *  `announce` (default true) drives the keyboard path's screen-
   *  reader feedback; the drag + button paths leave it harmless.
   *  Returns true iff the chain actually moved. */
  function commitReorder(from: number, to: number, announce = true): boolean {
    const ruleName = rules[from]?.name ?? "";
    const result = moveRuleToIndex(rules, from, to);
    if (!result.moved) return false;
    rules = result.rules;
    if (announce) {
      reorderAnnounce = describeRuleMove(ruleName, result, rules.length);
    }
    scheduleSave();
    return true;
  }

  // ── Slice 166 — mouse drag-to-reorder handlers ────────────────────
  //
  // HTML5 drag-and-drop on the rule row's grab handle. dragstart
  // records the source index; dragover on each row computes the drop
  // edge (slice 164's dropEdgeFromOffset) + the resolved final index
  // (resolveDropIndex) so the insertion indicator renders in the
  // right gap; drop commits via the shared commitReorder path.

  function onRuleDragStart(e: DragEvent, i: number) {
    dragFrom = i;
    dropIndex = null;
    if (e.dataTransfer) {
      e.dataTransfer.effectAllowed = "move";
      // Firefox requires data to be set for the drag to initiate.
      try {
        e.dataTransfer.setData("text/plain", String(i));
      } catch {
        // Some environments throw on setData; the drag still works.
      }
    }
  }

  function onRuleDragOver(e: DragEvent, i: number) {
    if (dragFrom === null) return;
    e.preventDefault(); // allow drop
    if (e.dataTransfer) e.dataTransfer.dropEffect = "move";
    const row = e.currentTarget as HTMLElement;
    const rect = row.getBoundingClientRect();
    const edge = dropEdgeFromOffset(e.clientY - rect.top, rect.height);
    // Suppress the indicator when hovering the dragged rule's own
    // flanking gaps (a move that would do nothing).
    if (isNoopDrop(dragFrom, i, edge, rules.length)) {
      dropIndex = null;
      return;
    }
    dropEdge = edge;
    dropIndex = resolveDropIndex(dragFrom, i, edge, rules.length);
  }

  function onRuleDrop(e: DragEvent, i: number) {
    if (dragFrom === null) return;
    e.preventDefault();
    const row = e.currentTarget as HTMLElement;
    const rect = row.getBoundingClientRect();
    const edge = dropEdgeFromOffset(e.clientY - rect.top, rect.height);
    const to = resolveDropIndex(dragFrom, i, edge, rules.length);
    const from = dragFrom;
    endRuleDrag();
    if (to >= 0) commitReorder(from, to);
  }

  function endRuleDrag() {
    dragFrom = null;
    dropIndex = null;
  }

  // ── Slice 167 — keyboard reorder (Alt+ArrowUp / Alt+ArrowDown) ─────
  //
  // a11y fallback so the chain is reorderable without a mouse. Bound
  // on each row's grab handle; resolveRuleReorderKey (slice 165)
  // classifies the chord into a move intent, commitReorder applies it
  // (announcing via aria-live), and focus follows the moved handle so
  // a repeated Alt+Arrow keeps walking the same rule.
  function onHandleKeydown(e: KeyboardEvent, i: number) {
    const intent = resolveRuleReorderKey(
      {
        key: e.key,
        altKey: e.altKey,
        metaKey: e.metaKey,
        ctrlKey: e.ctrlKey,
        shiftKey: e.shiftKey,
      },
      i,
      rules.length,
    );
    if (intent.kind === "none") return;
    e.preventDefault();
    e.stopPropagation();
    if (commitReorder(intent.from, intent.to)) {
      // Keep focus on the same rule's handle at its new position so
      // the user can chain Alt+Arrow presses without re-focusing.
      const target = intent.to;
      queueMicrotask(() => {
        handleRefs[target]?.focus();
      });
    }
  }

  /** Per-row grab-handle element refs, for focus-follow after a
   *  keyboard reorder. */
  let handleRefs = $state<(HTMLButtonElement | null)[]>([]);

  function setPredicateKind(i: number, kind: RulePredicate["kind"]) {
    rules[i].predicate = emptyPredicate(kind);
    rules = rules;
    scheduleSave();
  }

  function setNeedles(i: number, joined: string) {
    const p = rules[i].predicate;
    if (p.kind === "text-contains-all") {
      p.needles = joined
        .split(",")
        .map((s) => s.trim())
        .filter(Boolean);
      rules = rules;
      scheduleSave();
    }
  }

  // -------------------------------------------------------------------
  // Display helpers
  // -------------------------------------------------------------------

  function ruleNameAt(idx: number): string {
    return rules[idx]?.name?.trim() || `Rule ${idx + 1}`;
  }

  function savedLabel(): string {
    if (saving) return "Saving…";
    if (!savedAt) return "";
    const ago = Math.floor((Date.now() - savedAt) / 1000);
    if (ago < 2) return "Saved ✓";
    if (ago < 60) return `Saved ${ago}s ago`;
    return "Saved";
  }
</script>

<svelte:window onkeydown={onWindowKeydown} />

<section class="rules-editor" data-tour="hopper-rules">
  <header class="head">
    <div>
      <h3>Routing rules</h3>
      <p class="sub">
        First match wins. Files that match no rule fall through to this
        watch's defaults
        {#if watchRecipeId}<span class="kbd">{watchRecipeId}</span>{/if}
        → <code>{basename(watchOutput) || watchOutput}</code>.
      </p>
    </div>
    <div class="head-actions">
      {#if savedLabel()}
        <span class="saved" class:err={errorMsg}>{savedLabel()}</span>
      {/if}
      <button
        class="ghost"
        onclick={() => (backfillOpen = true)}
        title="Apply these rules to PDFs already in this folder (Cmd+Shift+B)"
      >
        Test on this folder…
      </button>
      <button
        class="ghost"
        class:active={coverageOpen}
        onclick={toggleCoverage}
        title="Show per-rule coverage against the last {coverageSampleLimit} runs"
        aria-expanded={coverageOpen}
        aria-controls="hopper-coverage-panel"
      >
        Coverage{coverage ? ` · ${coverage.total_samples}` : ""}
      </button>
      <button class="primary" onclick={addRule}>+ Add rule</button>
    </div>
  </header>

  {#if errorMsg}
    <div class="error">{errorMsg}</div>
  {/if}

  <div class="split">
    <!-- ============== LEFT: rule chain ============== -->
    <!-- Slice 167 — aria-live region announcing keyboard reorders to
         screen readers ("Moved Catch-all to position 1 of 3"). Visually
         hidden; polite so it doesn't interrupt the user mid-action. -->
    <p class="sr-only" aria-live="polite" role="status">{reorderAnnounce}</p>
    <ol class="rules">
      {#if loading}
        <li class="empty"><span class="spinner"></span> Loading rules…</li>
      {:else if rules.length === 0}
        <li class="empty">
          <div class="empty-icon">🎯</div>
          <div>
            <strong>No rules yet.</strong>
            All files in <code>{basename(watchSource) || watchSource}</code>
            run the watch defaults.
            <br />
            Add a rule to route, say, tax PDFs to a different folder.
          </div>
        </li>
      {:else}
        {#each rules as rule, i (i)}
          <li
            class="rule"
            class:dragging={dragFrom === i}
            class:drop-before={dropIndex === i && dropEdge === "before"}
            class:drop-after={dropIndex === i && dropEdge === "after"}
            ondragover={(e) => onRuleDragOver(e, i)}
            ondrop={(e) => onRuleDrop(e, i)}
            ondragend={endRuleDrag}
            draggable={dragFrom === i}
          >
            <div class="rule-head">
              <button
                class="grip"
                aria-label="Reorder {ruleNameAt(i)}. Drag to move, or press Alt with Arrow Up or Arrow Down."
                title="Drag to reorder · Alt+↑/↓"
                bind:this={handleRefs[i]}
                draggable="true"
                ondragstart={(e) => onRuleDragStart(e, i)}
                ondragend={endRuleDrag}
                onkeydown={(e) => onHandleKeydown(e, i)}
              >
                <svg width="10" height="16" viewBox="0 0 10 16" aria-hidden="true">
                  <circle cx="2.5" cy="3" r="1.2" />
                  <circle cx="7.5" cy="3" r="1.2" />
                  <circle cx="2.5" cy="8" r="1.2" />
                  <circle cx="7.5" cy="8" r="1.2" />
                  <circle cx="2.5" cy="13" r="1.2" />
                  <circle cx="7.5" cy="13" r="1.2" />
                </svg>
              </button>
              <div class="reorder">
                <button
                  class="rbtn"
                  disabled={i === 0}
                  onclick={() => moveUp(i)}
                  title="Move up">↑</button
                >
                <button
                  class="rbtn"
                  disabled={i === rules.length - 1}
                  onclick={() => moveDown(i)}
                  title="Move down">↓</button
                >
              </div>
              <span class="prio">#{i + 1}</span>
              <input
                class="name"
                bind:value={rule.name}
                oninput={scheduleSave}
                placeholder="Rule name"
              />
              <button
                class="del"
                onclick={() => removeRule(i)}
                title="Delete this rule">×</button
              >
            </div>

            <div class="rule-body">
              <div class="row">
                <label for="hre-f1">IF</label>
                <select id="hre-f1"
                  value={rule.predicate.kind}
                  onchange={(e) =>
                    setPredicateKind(
                      i,
                      (e.currentTarget as HTMLSelectElement)
                        .value as RulePredicate["kind"],
                    )}
                >
                  {#each PREDICATE_KINDS as k (k)}
                    <option value={k}>{predicateLabel(k)}</option>
                  {/each}
                </select>

                {#if rule.predicate.kind === "filename-glob" || rule.predicate.kind === "filename-regex"}
                  <input
                    class="grow mono"
                    bind:value={rule.predicate.pattern}
                    oninput={scheduleSave}
                    placeholder={rule.predicate.kind === "filename-glob"
                      ? "tax_*.pdf"
                      : "receipt|invoice"}
                  />
                {:else if rule.predicate.kind === "text-contains-all"}
                  <input
                    class="grow mono"
                    value={rule.predicate.needles.join(", ")}
                    oninput={(e) =>
                      setNeedles(
                        i,
                        (e.currentTarget as HTMLInputElement).value,
                      )}
                    placeholder="invoice, due date, total"
                  />
                {:else if rule.predicate.kind === "page-count-between"}
                  <input
                    type="number"
                    min="1"
                    bind:value={rule.predicate.min}
                    oninput={scheduleSave}
                  />
                  <span class="dash">to</span>
                  <input
                    type="number"
                    min="1"
                    bind:value={rule.predicate.max}
                    oninput={scheduleSave}
                  />
                {:else if rule.predicate.kind === "size-over"}
                  <input
                    type="number"
                    min="0"
                    step="1000"
                    bind:value={rule.predicate.bytes}
                    oninput={scheduleSave}
                  />
                  <span class="dash">bytes</span>
                {/if}
              </div>

              <div class="row">
                <label for="hre-f2">THEN</label>
                <input id="hre-f2"
                  class="grow"
                  bind:value={rule.action.recipe_id}
                  oninput={scheduleSave}
                  placeholder="recipe id (blank = inherit)"
                />
                <input
                  class="grow"
                  bind:value={rule.action.output_dir}
                  oninput={scheduleSave}
                  placeholder="→ output dir (blank = inherit)"
                />
                <input
                  class="grow mono"
                  bind:value={rule.action.rename_pattern}
                  oninput={scheduleSave}
                  placeholder="{`{date}_{ai_title}.pdf`}"
                />
              </div>
              <div class="summary">{formatPredicate(rule.predicate)}</div>
            </div>
          </li>
        {/each}
      {/if}
    </ol>

    <!-- ============== RIGHT: live preview ============== -->
    <aside class="preview">
      <div class="preview-head">
        <h4>Live preview</h4>
        {#if previewing}<span class="dot"></span>{/if}
      </div>
      <p class="hint">
        Watching the last few files in
        <code>{basename(watchSource) || watchSource}</code>. Edits
        re-evaluate instantly.
      </p>

      <label class="testlabel">
        What-if filename
        <input
          class="mono"
          bind:value={testFilename}
          oninput={() => schedulePreview()}
          placeholder="test_filename.pdf"
        />
      </label>

      {#if matchMatrix.length === 0}
        <div class="preview-empty">
          {rules.length === 0
            ? "Add a rule to see how it routes."
            : "No candidate files yet — type one above."}
        </div>
      {:else}
        <ul class="matrix">
          {#each matchMatrix as row (row.file)}
            <li class="mrow">
              <div class="mfile mono">{row.file}</div>
              <div class="chips">
                {#each row.perRule as cell, idx (idx)}
                  <span
                    class="chip"
                    class:on={cell.matched}
                    class:win={row.resolved.matched_index === idx}
                    title={cell.matched
                      ? `Matches: ${ruleNameAt(idx)}`
                      : `Skipped: ${ruleNameAt(idx)}`}
                  >
                    {cell.matched ? "✓" : "·"}
                    <span class="chip-label">{ruleNameAt(idx)}</span>
                  </span>
                {/each}
              </div>
              <div class="dest">
                <span class="arrow">→</span>
                {#if row.resolved.matched_rule}
                  <span class="badge win"
                    >{row.resolved.matched_rule}</span
                  >
                {:else}
                  <span class="badge default">default</span>
                {/if}
                <code class="outdir"
                  >{basename(row.resolved.output_dir) ||
                    row.resolved.output_dir}</code
                >
                {#if row.resolved.recipe_id}
                  <span class="badge recipe">{row.resolved.recipe_id}</span>
                {/if}
              </div>
            </li>
          {/each}
        </ul>
      {/if}
    </aside>
  </div>

  {#if coverageOpen}
    <section
      id="hopper-coverage-panel"
      class="coverage"
      aria-label="Rule coverage analyzer"
    >
      <header class="cov-head">
        <div class="cov-title">
          <h4>Coverage</h4>
          <span class="cov-summary">
            {coverage ? summarizeCoverage(coverage) : "Loading…"}
          </span>
          {#if coverageHealth && coverageHealth.kind !== "empty"}
            {#if coverageHealthTarget !== null}
              <button
                type="button"
                class="cov-health cov-health-btn"
                class:healthy={coverageHealth.kind === "healthy"}
                class:warn={coverageHealth.kind === "warn"}
                class:critical={coverageHealth.kind === "critical"}
                class:active={coverageFilter === coverageHealthTarget}
                title={coverageFilter === coverageHealthTarget
                  ? `Clear ${coverageHealthTarget}-rule filter`
                  : `Show only ${coverageHealthTarget} rules — ${coverageHealth.text}`}
                aria-label="Chain health: {coverageHealth.text}. Click to filter to {coverageHealthTarget} rules."
                onclick={clickCoverageHealth}
              >{coverageHealth.text}</button>
            {:else}
              <span
                class="cov-health"
                class:healthy={coverageHealth.kind === "healthy"}
                class:warn={coverageHealth.kind === "warn"}
                class:critical={coverageHealth.kind === "critical"}
                title={coverageHealth.text}
                aria-label="Chain health: {coverageHealth.text}"
              >{coverageHealth.text}</span>
            {/if}
            <!-- Slice 142 — Fix all (N) batch fix-it button anchored
                 next to the chain-health chip. Renders only when
                 the planner produced ≥1 proposals; color is the
                 worst-tier present (worstReorderConfidence). -->
            {#if reorderProposals.length > 0 && fixAllConfidence !== null}
              <div class="cov-fixall-anchor">
                <button
                  type="button"
                  class="cov-fixall-btn"
                  class:conf-high={fixAllConfidence === "high"}
                  class:conf-medium={fixAllConfidence === "medium"}
                  class:conf-low={fixAllConfidence === "low"}
                  class:open={openFixAll}
                  disabled={fixItBusy}
                  onclick={openFixAllPopover}
                  aria-expanded={openFixAll}
                  aria-controls="hopper-fixall-popover"
                  title={`${fixAllBreakdown} — click to apply every reorder`}
                >Fix all · {reorderProposals.length}</button>
                {#if openFixAll}
                  <div
                    id="hopper-fixall-popover"
                    class="cov-fixall-popover"
                    class:conf-high={fixAllConfidence === "high"}
                    class:conf-medium={fixAllConfidence === "medium"}
                    class:conf-low={fixAllConfidence === "low"}
                    role="dialog"
                    aria-label="Apply every reorder fix"
                  >
                    <p class="cov-fixall-header">
                      <span class="cov-fixall-breakdown">{fixAllBreakdown}</span>
                      <span class="cov-fixall-tone">
                        {describeReorderConfidence(fixAllConfidence)}
                      </span>
                    </p>
                    <ul class="cov-fixall-list">
                      {#each reorderProposals as proposal (proposal.rule_index)}
                        {@const tier = reorderProposalConfidence(proposal)}
                        <li class="cov-fixall-item">
                          <span
                            class="cov-fixall-dot"
                            class:conf-high={tier === "high"}
                            class:conf-medium={tier === "medium"}
                            class:conf-low={tier === "low"}
                            aria-hidden="true"
                          ></span>
                          <span class="cov-fixall-copy">{formatReorderProposal(proposal)}</span>
                        </li>
                      {/each}
                    </ul>
                    <div class="cov-fixall-actions">
                      <button
                        type="button"
                        class="cov-fixall-cancel"
                        onclick={closeFixAllPopover}
                      >Cancel</button>
                      <button
                        type="button"
                        class="cov-fixall-apply"
                        disabled={fixItBusy}
                        onclick={() => void applyFixAll()}
                      >{fixItBusy ? "Applying…" : `Apply ${reorderProposals.length}`}</button>
                    </div>
                  </div>
                {/if}
              </div>
            {/if}
          {/if}
          {#if coverageLoading}
            <span class="dot"></span>
          {/if}
        </div>
        <div class="cov-actions">
          <label class="cov-limit">
            Sample size
            <input
              type="number"
              min="1"
              max="1000"
              step="10"
              value={coverageSampleLimit}
              onchange={(e) =>
                setSampleLimit(
                  Number((e.currentTarget as HTMLInputElement).value),
                )}
            />
          </label>
          <button
            class="ghost"
            onclick={refreshCoverage}
            disabled={coverageLoading}
            title="Recompute coverage"
          >Refresh</button>
          <div class="cov-export-anchor">
            <button
              type="button"
              class="ghost"
              onclick={() => (coverageExportMenuOpen = !coverageExportMenuOpen)}
              disabled={coverage === null
                || coverage.rules.length === 0
                || coverageExporting}
              aria-haspopup="menu"
              aria-expanded={coverageExportMenuOpen}
              title={coverage && coverage.rules.length > 0
                ? `Save the coverage report (${coverage.rules.length} rule${coverage.rules.length === 1 ? "" : "s"})`
                : "Add a rule before exporting the coverage report"}
            >{coverageExporting ? "Exporting…" : "Export…"}</button>
            {#if coverageExportMenuOpen && coverage && coverage.rules.length > 0}
              <div class="cov-export-menu" role="menu">
                <button
                  type="button"
                  role="menuitem"
                  onclick={() => void exportCoverage("csv")}
                  disabled={coverageExporting}
                  title="RFC-4180 CSV with per-rule rows + trailing fall-through row"
                >Export as CSV</button>
                <button
                  type="button"
                  role="menuitem"
                  onclick={() => void exportCoverage("json")}
                  disabled={coverageExporting}
                  title="Self-describing JSON envelope with chain-health totals"
                >Export as JSON</button>
              </div>
            {/if}
          </div>
        </div>
      </header>
      {#if coverageExportToast}
        <div class="cov-toast-row">
          <p class="cov-export-toast" role="status">{coverageExportToast}</p>
          {#if undoStatus !== null}
            {#if undoStatus.kind === "ready"}
              <button
                type="button"
                class="cov-undo-btn"
                onclick={applyUndo}
                disabled={undoBusy}
                title={undoLabel}
                aria-label={undoLabel}
              >
                {undoLabel}
              </button>
            {:else if undoStatus.kind === "stale"}
              <span
                class="cov-undo-stale"
                role="status"
                title={undoLabel}
                aria-label={undoLabel}
              >
                {undoLabel}
              </span>
            {/if}
            {#if undoStepChip}
              <!-- Slice 152 — cascade counter chip.
                   Slice 157 (round-32) — chip is now a BUTTON that
                   opens a per-entry jump popover. The chip still
                   surfaces only when the ring has > 1 entries (a
                   single entry IS the round-30 surface; no chip
                   needed). Counter reads newest-first so "Step 1
                   of 3" means the surfaced button targets the
                   newest entry and 2 more cascading undos are
                   queued. Darkens when the ring is at capacity so
                   the user knows the next apply will evict the
                   oldest entry. -->
              <div class="cov-undo-chip-anchor">
                <button
                  type="button"
                  class="cov-undo-chip"
                  class:full={undoSelection.totalEntries === UNDO_RING_CAPACITY}
                  class:open={undoPopoverOpen}
                  onclick={toggleUndoPopover}
                  aria-haspopup="menu"
                  aria-expanded={undoPopoverOpen}
                  aria-label="{undoStepChip} — {undoSelection.totalEntries === UNDO_RING_CAPACITY ? 'ring at capacity' : 'cascading undos available'} — click to open jump menu ({formatUndoShortcutChord('open-popover', undoShortcutPlatform)})"
                  title={undoSelection.totalEntries === UNDO_RING_CAPACITY
                    ? `Undo ring at capacity — click to jump directly to any entry (next fix evicts the oldest) · ${formatUndoShortcutChord("open-popover", undoShortcutPlatform)}`
                    : `${undoSelection.totalEntries - 1} more cascading undo${undoSelection.totalEntries - 1 === 1 ? "" : "s"} available — click to jump directly to any entry · ${formatUndoShortcutChord("open-popover", undoShortcutPlatform)}`}
                >
                  {undoStepChip}
                </button>
                {#if undoPopoverOpen}
                  <!-- Slice 157 — cascade-jump popover. Per-row:
                       - Active target (newest ready): static "Active
                         target — use the cascade button" copy.
                       - Older ready: "Jump here" button with the
                         slice-154 plan copy as title/aria.
                       - Stale: disabled badge with live stale reason.
                       - Noop (snapshot matches live): disabled
                         "Already matches current chain". -->
                  <div
                    class="cov-undo-jump-popover"
                    role="menu"
                    aria-label="Cascade undo jump targets"
                  >
                    <!-- Slice 162 (round-33) — header now shows the
                         ring-health copy + a Relative/Absolute toggle.
                         The toggle is a single-button pill so it stays
                         inside one row at the popover width. -->
                    <div class="cov-undo-jump-header-row">
                      <p class="cov-undo-jump-header">
                        {ringHealthCopy}
                      </p>
                      <button
                        type="button"
                        class="cov-undo-jump-ts-toggle"
                        onclick={toggleCaptureMode}
                        title={captureTimestampMode === "absolute"
                          ? "Showing absolute timestamps — click to switch to relative (\"2m ago\")"
                          : "Showing relative timestamps — click to switch to absolute (\"Today 14:23\") for cross-session audit"}
                        aria-label={`Toggle timestamp mode (currently ${describeCaptureTimestampMode(captureTimestampMode)})`}
                      >
                        {captureTimestampMode === "absolute" ? "Abs" : "Rel"}
                      </button>
                    </div>
                    <ul class="cov-undo-jump-list">
                      {#each jumpableRows as row (row.capturedAt)}
                        <li
                          class="cov-undo-jump-row"
                          class:active={row.isActiveTarget}
                          class:focused={focusedJumpRowIndex === row.ringIndex}
                        >
                          <div class="cov-undo-jump-meta">
                            <span class="cov-undo-jump-step">Step {row.stepNumber}</span>
                            <span class="cov-undo-jump-label">{row.label}</span>
                            <span
                              class="cov-undo-jump-age"
                              class:abs={captureTimestampMode === "absolute"}
                            >
                              {formatJumpableRowTimestamp(row.capturedAt, captureTimestampMode)}
                            </span>
                          </div>
                          {#if row.isActiveTarget}
                            <span
                              class="cov-undo-jump-active"
                              title="Active target — use the cascade Undo button to revert this step ({formatUndoShortcutChord('cascade', undoShortcutPlatform)})"
                            >
                              Active target
                            </span>
                          {:else if row.status.kind === "stale"}
                            <span
                              class="cov-undo-jump-stale"
                              title={row.status.reason}
                            >
                              Unavailable
                            </span>
                          {:else if row.status.kind === "noop"}
                            <span
                              class="cov-undo-jump-noop"
                              title="Snapshot already matches the current chain"
                            >
                              No change
                            </span>
                          {:else}
                            <button
                              type="button"
                              class="cov-undo-jump-btn"
                              bind:this={jumpRowButtons[row.ringIndex]}
                              onclick={() => void applyUndoJump(row.ringIndex)}
                              onfocus={() => { focusedJumpRowIndex = row.ringIndex; }}
                              disabled={undoJumpBusy || row.plan === null || !canApplyUndoJump(row.plan)}
                              title={row.plan ? describeUndoJumpPlan(row.plan) : ""}
                              aria-label={row.plan ? describeUndoJumpPlan(row.plan) : "Jump here"}
                            >
                              Jump here
                            </button>
                          {/if}
                        </li>
                      {/each}
                    </ul>
                    <!-- Slice 160 (round-33) — keyboard hint footer.
                         Surfaces the shortcut chords inline so a power
                         user who opened the popover via Cmd-Shift-Z
                         immediately learns the rest of the gesture
                         vocabulary without leaving the chain editor.
                         Hidden when there are no focusable rows (the
                         row-walk shortcuts would be no-ops). -->
                    {#if focusableJumpCount > 0}
                      <div class="cov-undo-jump-kbd-hint" aria-hidden="true">
                        <span class="cov-undo-jump-kbd-pair">
                          <kbd>{formatUndoShortcutChord("focus-prev", undoShortcutPlatform)}</kbd>
                          <kbd>{formatUndoShortcutChord("focus-next", undoShortcutPlatform)}</kbd>
                          walk
                        </span>
                        <span class="cov-undo-jump-kbd-pair">
                          <kbd>{formatUndoShortcutChord("activate", undoShortcutPlatform)}</kbd>
                          jump
                        </span>
                        <span class="cov-undo-jump-kbd-pair">
                          <kbd>{formatUndoShortcutChord("jump-oldest", undoShortcutPlatform)}</kbd>
                          oldest
                        </span>
                        <span class="cov-undo-jump-kbd-pair">
                          <kbd>Esc</kbd>
                          close
                        </span>
                      </div>
                    {/if}
                  </div>
                {/if}
              </div>
            {/if}
          {/if}
        </div>
      {/if}

      {#if coverageError}
        <div class="cov-error" role="alert">{coverageError}</div>
      {/if}

      {#if coverage}
        {#if coverage.total_samples === 0}
          <div class="cov-empty">
            No recent runs in this watch's log yet. Drop a file into
            <code>{basename(watchSource) || watchSource}</code>
            and re-open coverage to see the rules light up.
          </div>
        {:else if coverage.rules.length === 0}
          <div class="cov-empty">
            No rules yet — every sample falls through to the watch
            defaults. Add a rule above to start routing.
          </div>
        {:else}
          <!-- Slice 132 — diagnostic filter row. The chain-health
               chip (above) is the one-click affordance; this row
               surfaces the explicit "narrow to" controls + the
               clear button. Always visible when the chain has any
               rules so a user can audit by diagnostic kind even on
               a "healthy" chain (e.g. before-and-after a rule edit). -->
          <div class="cov-filters" role="group" aria-label="Filter rules by diagnostic">
            {#each COVERAGE_FILTER_KINDS as kind (kind)}
              {@const k = kind as CoverageDiagnosticFilter}
              <button
                type="button"
                class="cov-filter-chip"
                class:active={coverageFilter === k}
                onclick={() => setCoverageFilter(k)}
                title={k === "all"
                  ? "Show every rule in the chain"
                  : `Narrow to rules whose diagnostic is "${k}"`}
                aria-pressed={coverageFilter === k}
              >{k === "all" ? "All" : k.charAt(0).toUpperCase() + k.slice(1)}</button>
            {/each}
            <span class="cov-filter-summary" aria-live="polite">
              {coverageFilterSummary}
            </span>
            {#if coverageFilter !== "all"}
              <button
                type="button"
                class="cov-filter-clear"
                onclick={clearCoverageFilter}
                title="Reset to show every rule (Esc)"
              >Clear filter</button>
            {/if}
          </div>
          {#if displayedCoverage && displayedCoverage.rules.length === 0}
            <div class="cov-empty cov-empty-filter">
              No rules match the
              <strong>{coverageFilter}</strong> filter — every rule
              is in a different diagnostic bucket. Try another
              filter, or
              <button
                type="button"
                class="link"
                onclick={clearCoverageFilter}
              >clear the filter</button>.
            </div>
          {/if}
          <ul class="cov-list" class:filtered={coverageFilter !== "all"}>
            {#each displayedCoverage?.rules ?? [] as row (row.index)}
              {@const diagnostic = ruleCoverageDiagnostic(row)}
              {@const firstPct = ruleMatchPercent(row, coverage)}
              {@const wouldPct = coverage.total_samples
                ? (row.would_match / coverage.total_samples) * 100
                : 0}
              {@const bucket = ruleBucket(row.index)}
              {@const isOpen = openBucket !== null && sampleBucketEquals(openBucket, bucket)}
              {@const fixItProposal = proposalByRuleIndex.get(row.index) ?? null}
              {@const fixItConfidence = fixItProposal
                ? reorderProposalConfidence(fixItProposal)
                : null}
              {@const fixItOpen = openFixIt === row.index}
              <li class="cov-row-wrap">
                <button
                  type="button"
                  class="cov-row"
                  class:dead={diagnostic === "dead"}
                  class:open={isOpen}
                  onclick={() => openDrilldown(bucket)}
                  aria-expanded={isOpen}
                  aria-controls="hopper-drilldown-rule-{row.index}"
                  title={row.first_match === 0
                    ? `${row.name || "(unnamed)"} — no samples in this bucket; click for empty-state details`
                    : `Show the ${row.first_match} sample${row.first_match === 1 ? "" : "s"} this rule routed`}
                >
                  <div class="cov-name">
                    <span class="cov-idx">#{row.index + 1}</span>
                    <span class="cov-rname">{row.name || "(unnamed)"}</span>
                    {#if diagnostic === "dead"}
                      <span class="cov-chip dead" title="No samples reach this rule — shadowed by an earlier rule. Reorder it earlier to fire."
                        >Dead at position</span>
                    {:else if diagnostic === "zero"}
                      <span class="cov-chip zero" title="Predicate too narrow — matches none of the sampled files in isolation either."
                        >No matches</span>
                    {:else if diagnostic === "shadowed"}
                      <span class="cov-chip shadow" title="Predicate matches {row.would_match} samples in isolation but only routes {row.first_match} at this position — partly shadowed by an earlier rule."
                        >Partly shadowed</span>
                    {/if}
                  </div>
                  <div class="cov-bar">
                    <div
                      class="cov-bar-would"
                      style="width: {wouldPct}%"
                      title="Would match {row.would_match} samples in isolation ({wouldPct.toFixed(0)}%)"
                    ></div>
                    <div
                      class="cov-bar-first"
                      style="width: {firstPct}%"
                      title="Routes {row.first_match} samples at this position ({firstPct.toFixed(0)}%)"
                    ></div>
                  </div>
                  <div class="cov-counts">
                    <span class="cov-num">{row.first_match}</span>
                    <span class="cov-sep">/</span>
                    <span class="cov-num would">{row.would_match}</span>
                    <span class="cov-chev" aria-hidden="true">{isOpen ? "▾" : "▸"}</span>
                  </div>
                </button>
                <!-- Slice 137 — fix-it pill anchored to the dead row.
                     Renders OUTSIDE the cov-row <button> so it can be
                     a nested <button> without nesting HTML buttons.
                     Confidence tier drives the color treatment
                     (high=green / medium=orange / low=muted). -->
                {#if diagnostic === "dead" && fixItProposal && fixItConfidence}
                  <div class="cov-fixit-anchor">
                    <button
                      type="button"
                      class="cov-fixit-pill"
                      class:conf-high={fixItConfidence === "high"}
                      class:conf-medium={fixItConfidence === "medium"}
                      class:conf-low={fixItConfidence === "low"}
                      class:open={fixItOpen}
                      disabled={fixItBusy}
                      onclick={() => openFixItPopover(row.index)}
                      aria-expanded={fixItOpen}
                      aria-controls="hopper-fixit-{row.index}"
                      title={formatReorderProposal(fixItProposal)}
                    >Fix it{fixItProposal.samples_recovered > 0
                      ? ` · +${fixItProposal.samples_recovered}`
                      : ""}</button>
                    {#if fixItOpen}
                      <div
                        id="hopper-fixit-{row.index}"
                        class="cov-fixit-popover"
                        class:conf-high={fixItConfidence === "high"}
                        class:conf-medium={fixItConfidence === "medium"}
                        class:conf-low={fixItConfidence === "low"}
                        role="dialog"
                        aria-label="Apply fix-it reorder for {fixItProposal.rule_name || `Rule #${row.index + 1}`}"
                      >
                        <p class="cov-fixit-copy">
                          {formatReorderProposal(fixItProposal)}
                        </p>
                        <p class="cov-fixit-tone">
                          {describeReorderConfidence(fixItConfidence)}
                        </p>
                        <div class="cov-fixit-actions">
                          <button
                            type="button"
                            class="cov-fixit-cancel"
                            onclick={closeFixItPopover}
                          >Cancel</button>
                          <button
                            type="button"
                            class="cov-fixit-apply"
                            disabled={fixItBusy}
                            onclick={() => applyFixIt(fixItProposal)}
                          >{fixItBusy ? "Applying…" : "Apply"}</button>
                        </div>
                      </div>
                    {/if}
                  </div>
                {/if}
                {#if isOpen}
                  <div
                    id="hopper-drilldown-rule-{row.index}"
                    class="cov-drilldown"
                    role="region"
                    aria-label="Files in {describeBucket(bucket, rules.map((r) => r.name))}"
                  >
                    {@render renderDrilldownBody()}
                  </div>
                {/if}
              </li>
            {/each}
            {#if coverageFilter === "all"}
              <!-- Slice 132 — fall-through synthetic row only renders
                   when the diagnostic filter is "all". A narrowing
                   filter narrows to RULES, and the fall-through is
                   not a rule bucket — hiding it while filtered
                   keeps the panel's focus on the user's question
                   ("which rules are dead?") and avoids confusing
                   the per-rule export filename's "_dead_" slug
                   with the unrelated fall-through count. -->
              <li class="cov-row-wrap">
              <button
                type="button"
                class="cov-row fallthrough"
                class:open={openBucket !== null && sampleBucketEquals(openBucket, FALLTHROUGH_BUCKET)}
                onclick={() => openDrilldown(FALLTHROUGH_BUCKET)}
                aria-expanded={openBucket !== null && sampleBucketEquals(openBucket, FALLTHROUGH_BUCKET)}
                aria-controls="hopper-drilldown-fallthrough"
                title="Show the {coverage.fallthrough} file{coverage.fallthrough === 1 ? '' : 's'} that fell through to the watch defaults"
              >
                <div class="cov-name">
                  <span class="cov-idx">—</span>
                  <span class="cov-rname">Fall-through to watch defaults</span>
                </div>
                <div class="cov-bar">
                  <div
                    class="cov-bar-fall"
                    style="width: {fallthroughPercent(coverage)}%"
                    title="{coverage.fallthrough} samples ({fallthroughPercent(coverage).toFixed(0)}%) fell through to the watch defaults"
                  ></div>
                </div>
                <div class="cov-counts">
                  <span class="cov-num fall">{coverage.fallthrough}</span>
                  <span class="cov-chev" aria-hidden="true">{openBucket !== null && sampleBucketEquals(openBucket, FALLTHROUGH_BUCKET) ? "▾" : "▸"}</span>
                </div>
              </button>
              {#if openBucket !== null && sampleBucketEquals(openBucket, FALLTHROUGH_BUCKET)}
                <div
                  id="hopper-drilldown-fallthrough"
                  class="cov-drilldown"
                  role="region"
                  aria-label="Files that fell through to the watch defaults"
                >
                  {@render renderDrilldownBody()}
                </div>
              {/if}
            </li>
            {/if}
          </ul>
          <p class="cov-legend">
            Solid bar = samples this rule actually routes (first-match).
            Lighter overlay = samples it would catch in isolation.
            <strong>Dead at position</strong> means the rule never fires
            because an earlier rule wins first; move it up to fix.
            Click any row to see which files landed in that bucket.
          </p>
        {/if}
      {/if}
    </section>
  {/if}
</section>

{#snippet renderDrilldownBody()}
  <header class="drill-head">
    <div class="drill-title">
      <strong>{openBucket ? describeBucket(openBucket, rules.map((r) => r.name)) : ""}</strong>
      <span class="drill-sub">
        {drilldown ? describeDrilldown(drilldown) : (drilldownLoading ? "Loading…" : "")}
      </span>
    </div>
    <div class="drill-actions">
      <label class="drill-cap">
        Show
        <input
          type="number"
          min="1"
          max="1000"
          step="5"
          value={drilldownPreviewCap}
          onchange={(e) =>
            setDrilldownPreviewCap(
              Number((e.currentTarget as HTMLInputElement).value),
            )}
        />
      </label>
      <button
        type="button"
        class="ghost mini"
        onclick={() => void refreshDrilldown()}
        disabled={drilldownLoading}
        title="Reload this bucket"
      >Reload</button>
      <button
        type="button"
        class="ghost mini"
        onclick={() => void exportDrilldownCsv()}
        disabled={drilldownExporting
          || drilldownLoading
          || drilldown === null
          || drilldown.samples.length === 0}
        title={drilldown && drilldown.samples.length > 0
          ? `Save ${drilldown.samples.length} ${drilldown.samples.length === 1 ? "file" : "files"} as CSV`
          : "No files in this bucket to export"}
      >{drilldownExporting ? "Exporting…" : "Export CSV"}</button>
      <button
        type="button"
        class="ghost mini"
        onclick={() => void exportDrilldownJson()}
        disabled={drilldownExporting
          || drilldownLoading
          || drilldown === null
          || drilldown.samples.length === 0}
        title={drilldown && drilldown.samples.length > 0
          ? `Save ${drilldown.samples.length} ${drilldown.samples.length === 1 ? "file" : "files"} as JSON envelope`
          : "No files in this bucket to export"}
      >{drilldownExporting ? "Exporting…" : "Export JSON"}</button>
      <button
        type="button"
        class="ghost mini"
        onclick={closeDrilldown}
        title="Close drilldown (Esc)"
        aria-label="Close drilldown"
      >Close</button>
    </div>
  </header>
  {#if drilldownExportToast}
    <p class="drill-export-toast" role="status">{drilldownExportToast}</p>
  {/if}
  {#if drilldownError}
    <p class="drill-error" role="alert">{drilldownError}</p>
  {:else if drilldownLoading && !drilldown}
    <p class="drill-loading">Loading sample files…</p>
  {:else if drilldown}
    {#if drilldown.samples.length === 0}
      <p class="drill-empty">
        {#if openBucket?.kind === "fallthrough"}
          No samples fell through — every recent file matched at least one rule.
        {:else}
          No samples in this bucket. Either no recent files matched this rule, or
          an earlier rule won first (look for the "Dead at position" / "Partly shadowed"
          chips above).
        {/if}
      </p>
    {:else}
      <ul class="drill-list" aria-label="Files in this bucket">
        {#each drilldown.samples as s (s.filename)}
          <li class="drill-item" title={s.filename}>
            <span class="drill-glyph" aria-hidden="true">▸</span>
            <span class="drill-fname">{s.filename}</span>
          </li>
        {/each}
      </ul>
      {#if drilldown.truncated}
        <p class="drill-trunc">
          Showing {drilldown.samples.length} of {drilldown.total_in_bucket}.
          Increase “Show” above to see more.
        </p>
      {/if}
    {/if}
  {/if}
{/snippet}

{#if backfillOpen}
  <HopperBackfillPanel
    {watchId}
    watchSource={watchSource}
    onClose={() => (backfillOpen = false)}
  />
{/if}

<style>
  .rules-editor {
    background: color-mix(in srgb, var(--text) 3%, transparent);
    border: 1px solid var(--border);
    border-radius: 14px;
    padding: 16px 18px;
    backdrop-filter: blur(24px) saturate(140%);
    margin: 12px 0;
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 16px;
    margin-bottom: 12px;
  }
  .head h3 {
    margin: 0;
    font-size: 14px;
    letter-spacing: 0.02em;
    text-transform: uppercase;
    color: var(--text);
  }
  .sub {
    margin: 4px 0 0;
    font-size: 12px;
    color: var(--text-2);
  }
  .head-actions {
    display: flex;
    gap: 10px;
    align-items: center;
  }
  .saved {
    font-size: 11px;
    color: var(--success);
    font-variant-numeric: tabular-nums;
  }
  .saved.err {
    color: var(--danger);
  }
  .primary {
    background: color-mix(in srgb, var(--accent) 18%, transparent);
    border: 1px solid color-mix(in srgb, var(--accent) 40%, transparent);
    color: var(--accent-text);
    border-radius: 8px;
    padding: 6px 12px;
    font-size: 12px;
    cursor: pointer;
  }
  .primary:hover {
    background: color-mix(in srgb, var(--accent) 28%, transparent);
  }
  .error {
    background: color-mix(in srgb, var(--danger) 12%, transparent);
    border: 1px solid color-mix(in srgb, var(--danger) 30%, transparent);
    color: var(--danger);
    padding: 6px 10px;
    border-radius: 8px;
    margin-bottom: 10px;
    font-size: 12px;
  }

  .split {
    display: grid;
    grid-template-columns: minmax(0, 1.4fr) minmax(280px, 1fr);
    gap: 16px;
  }
  @media (max-width: 1100px) {
    .split {
      grid-template-columns: 1fr;
    }
  }

  .rules {
    list-style: none;
    padding: 0;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .empty {
    display: flex;
    gap: 12px;
    padding: 14px;
    background: color-mix(in srgb, var(--text) 2%, transparent);
    border: 1px dashed var(--border);
    border-radius: 10px;
    color: var(--text-2);
    font-size: 13px;
  }
  .empty-icon {
    font-size: 22px;
  }
  .empty code {
    color: var(--accent-text);
  }

  .rule {
    position: relative;
    background: color-mix(in srgb, var(--text) 4%, transparent);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 8px 10px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    transition:
      opacity 0.12s ease,
      box-shadow 0.12s ease,
      transform 0.12s ease;
  }
  /* Slice 166 — the rule currently being dragged dims + lifts. */
  .rule.dragging {
    opacity: 0.4;
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.35);
    transform: scale(0.99);
  }
  /* Slice 166 — drop indicator: a glowing insertion line in the gap
     above (.drop-before) or below (.drop-after) the hovered row. The
     ::before is absolutely positioned to the row edge so it reads as
     "the dragged rule will land here". */
  .rule.drop-before::before,
  .rule.drop-after::before {
    content: "";
    position: absolute;
    left: 4px;
    right: 4px;
    height: 2px;
    border-radius: 2px;
    background: color-mix(in srgb, var(--accent) 95%, transparent);
    box-shadow: 0 0 7px color-mix(in srgb, var(--accent) 70%, transparent);
    pointer-events: none;
    z-index: 2;
  }
  .rule.drop-before::before {
    top: -5px;
  }
  .rule.drop-after::before {
    bottom: -5px;
  }
  .rule-head {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  /* Slice 166/167 — drag grab handle. Six-dot glyph, grab cursor;
     focus-ring for the keyboard reorder path. */
  .grip {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: none;
    border: none;
    padding: 2px 2px;
    margin: 0;
    cursor: grab;
    color: var(--text-2);
    border-radius: 4px;
    flex: 0 0 auto;
    touch-action: none;
  }
  .grip:hover {
    color: var(--accent-text);
    background: color-mix(in srgb, var(--accent) 10%, transparent);
  }
  .grip:active {
    cursor: grabbing;
  }
  .grip:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 65%, transparent);
    color: var(--accent-text);
  }
  .grip svg circle {
    fill: currentColor;
  }
  /* Visually-hidden but screen-reader-available (aria-live region). */
  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: -1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
    border: 0;
  }
  .reorder {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .rbtn {
    background: none;
    border: none;
    color: var(--text-2);
    cursor: pointer;
    font-size: 10px;
    line-height: 1;
    padding: 1px 4px;
  }
  .rbtn:disabled {
    opacity: 0.2;
    cursor: default;
  }
  .prio {
    font-family: ui-monospace, monospace;
    font-size: 11px;
    color: var(--accent-text);
    width: 28px;
  }
  .name {
    flex: 1;
    background: color-mix(in srgb, var(--text) 5%, transparent);
    border: 1px solid var(--border);
    color: var(--text);
    border-radius: 6px;
    padding: 4px 8px;
    font-size: 13px;
  }
  .del {
    background: none;
    border: none;
    color: var(--danger);
    cursor: pointer;
    font-size: 18px;
    width: 22px;
    height: 22px;
    border-radius: 4px;
  }
  .del:hover {
    background: color-mix(in srgb, var(--danger) 15%, transparent);
    color: var(--danger);
  }

  .rule-body {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 4px 0 2px 36px;
  }
  .row {
    display: flex;
    gap: 6px;
    align-items: center;
    flex-wrap: wrap;
  }
  .row label {
    font-family: ui-monospace, monospace;
    font-size: 10px;
    color: var(--text-2);
    width: 30px;
    letter-spacing: 0.05em;
  }
  .row input,
  .row select {
    background: color-mix(in srgb, var(--text) 5%, transparent);
    border: 1px solid var(--border);
    color: var(--text);
    border-radius: 6px;
    padding: 4px 8px;
    font-size: 12px;
  }
  .row input[type="number"] {
    width: 86px;
  }
  .grow {
    flex: 1 1 120px;
    min-width: 0;
  }
  .mono {
    font-family: ui-monospace, "SF Mono", monospace;
  }
  .dash {
    color: var(--text-2);
    font-size: 11px;
  }
  .summary {
    font-family: ui-monospace, monospace;
    font-size: 11px;
    color: var(--accent-text);
    padding-left: 30px;
  }

  /* ---------- preview pane ---------- */
  .preview {
    background: color-mix(in srgb, var(--text) 5%, transparent);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 12px;
    align-self: start;
  }
  .preview-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 4px;
  }
  .preview-head h4 {
    margin: 0;
    font-size: 12px;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text);
  }
  .preview .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--success);
    animation: pulse 1s ease-in-out infinite;
  }
  @keyframes pulse {
    0%,
    100% {
      opacity: 0.4;
    }
    50% {
      opacity: 1;
    }
  }
  .hint {
    font-size: 11px;
    color: var(--text-2);
    margin: 0 0 10px;
  }
  .hint code {
    color: var(--accent-text);
    font-size: 11px;
  }
  .testlabel {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 10px;
    color: var(--text-2);
    text-transform: uppercase;
    letter-spacing: 0.05em;
    margin-bottom: 10px;
  }
  .testlabel input {
    background: color-mix(in srgb, var(--text) 5%, transparent);
    border: 1px solid var(--border);
    color: var(--text);
    border-radius: 6px;
    padding: 5px 8px;
    font-size: 12px;
  }
  .preview-empty {
    color: var(--text-2);
    font-size: 12px;
    font-style: italic;
    padding: 10px 0;
  }
  .matrix {
    list-style: none;
    padding: 0;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .mrow {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 8px;
    background: color-mix(in srgb, var(--text) 2%, transparent);
    border: 1px solid var(--border);
    border-radius: 8px;
  }
  .mfile {
    font-size: 12px;
    color: var(--text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 8px;
    border-radius: 999px;
    font-size: 10px;
    background: rgba(160, 160, 160, 0.12);
    color: var(--text-2);
    border: 1px solid var(--border-strong);
    transition: all 0.15s ease;
  }
  .chip.on {
    background: color-mix(in srgb, var(--success) 22%, transparent);
    color: var(--success);
    border-color: color-mix(in srgb, var(--success) 40%, transparent);
  }
  .chip.win {
    background: color-mix(in srgb, var(--success) 42%, transparent);
    color: var(--text);
    border-color: color-mix(in srgb, var(--success) 45%, transparent);
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--success) 15%, transparent);
  }
  .chip-label {
    font-family: ui-monospace, monospace;
    font-size: 10px;
  }
  .dest {
    display: flex;
    gap: 6px;
    align-items: center;
    flex-wrap: wrap;
    font-size: 11px;
  }
  .arrow {
    color: var(--text-2);
  }
  .badge {
    padding: 1px 8px;
    border-radius: 999px;
    font-size: 10px;
    font-weight: 600;
  }
  .badge.win {
    background: color-mix(in srgb, var(--success) 20%, transparent);
    color: var(--success);
  }
  .badge.default {
    background: rgba(160, 160, 160, 0.18);
    color: var(--text-2);
  }
  .badge.recipe {
    background: color-mix(in srgb, var(--warning) 18%, transparent);
    color: var(--warning);
  }
  .outdir {
    color: var(--accent-text);
    font-size: 11px;
  }
  .kbd {
    font-family: ui-monospace, monospace;
    font-size: 11px;
    padding: 1px 5px;
    border-radius: 4px;
    background: color-mix(in srgb, var(--warning) 18%, transparent);
    color: var(--warning);
    margin: 0 2px;
  }
  .spinner {
    width: 12px;
    height: 12px;
    border: 2px solid var(--border-strong);
    border-top-color: color-mix(in srgb, var(--accent) 45%, transparent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  /* v3.40 Slice 82 — coverage panel ---------------------------------- */
  .coverage {
    margin-top: 14px;
    padding: 12px 14px 14px;
    background: color-mix(in srgb, var(--text) 2.5%, transparent);
    border: 1px solid var(--border);
    border-radius: 12px;
    animation: cov-in 140ms ease-out;
  }
  @keyframes cov-in {
    from { opacity: 0; transform: translateY(-2px); }
    to   { opacity: 1; transform: translateY(0); }
  }

  .cov-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 10px;
    flex-wrap: wrap;
  }
  .cov-title {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .cov-title h4 {
    margin: 0;
    font-size: 12px;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text);
  }
  .cov-summary {
    font-size: 12px;
    color: var(--text);
  }
  .cov-actions {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .cov-limit {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    color: var(--text);
  }
  .cov-limit input {
    width: 64px;
    padding: 4px 6px;
    background: color-mix(in srgb, var(--text) 5%, transparent);
    border: 1px solid var(--border);
    border-radius: 6px;
    color: inherit;
    font-size: 12px;
    font-family: ui-monospace, SFMono-Regular, monospace;
  }

  /* Slice 127 — chain-health chip beside the summary line. Three
     visual treatments: neutral healthy, warm warn, danger critical.
     Empty kind is filtered upstream so the chip never renders for
     "no samples yet" — the cov-summary's "Loading…" / "No recent
     runs" copy carries that state. */
  .cov-health {
    font-size: 11px;
    padding: 2px 8px;
    border-radius: 999px;
    border: 1px solid transparent;
    background: color-mix(in srgb, var(--text) 4%, transparent);
    color: var(--text);
    font-weight: 500;
    letter-spacing: 0.01em;
  }
  .cov-health.healthy {
    background: color-mix(in srgb, var(--success) 14%, transparent);
    border-color: color-mix(in srgb, color-mix(in srgb, var(--success) 45%, transparent) 32%, transparent);
    color: var(--success);
  }
  .cov-health.warn {
    background: color-mix(in srgb, var(--warning) 14%, transparent);
    border-color: color-mix(in srgb, color-mix(in srgb, var(--warning) 45%, transparent) 32%, transparent);
    color: var(--warning);
  }
  .cov-health.critical {
    background: color-mix(in srgb, var(--danger) 16%, transparent);
    border-color: color-mix(in srgb, color-mix(in srgb, var(--danger) 45%, transparent) 38%, transparent);
    color: var(--danger);
  }

  /* Slice 132 — chain-health chip as a button when clickable. The
     chip stays styled as a chip (same color treatment via class:);
     adding `cov-health-btn` overrides browser button defaults and
     gives it a pointer cursor + an `active` state when the chip's
     filter is currently selected. */
  .cov-health-btn {
    background: color-mix(in srgb, var(--text) 0%, transparent);
    font-family: inherit;
    line-height: 1;
    cursor: pointer;
    /* Reset default button border so the class:critical/warn/healthy
       color treatments take effect. */
    border-style: solid;
    border-width: 1px;
    transition:
      background 120ms ease,
      border-color 120ms ease,
      transform 60ms ease;
  }
  .cov-health-btn:hover {
    transform: translateY(-1px);
  }
  .cov-health-btn:focus-visible {
    outline: 2px solid color-mix(in srgb, color-mix(in srgb, var(--accent) 45%, transparent) 60%, transparent);
    outline-offset: 2px;
  }
  /* Filter-active chip — same color as the kind but with the
     active ring so the user knows the click landed somewhere. */
  .cov-health-btn.active {
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.18);
  }

  /* Slice 132 — diagnostic filter row. Inline row of chip-style
     toggle buttons + the live "Showing X of Y" summary + a Clear
     button when a narrowing filter is active. Sits above the
     cov-list and below the cov-actions row. */
  .cov-filters {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-bottom: 8px;
    flex-wrap: wrap;
  }
  .cov-filter-chip {
    font-family: inherit;
    font-size: 11px;
    line-height: 1;
    padding: 4px 9px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--text) 4%, transparent);
    border: 1px solid var(--border);
    color: var(--text);
    cursor: pointer;
    text-transform: lowercase;
    letter-spacing: 0.01em;
    transition:
      background 120ms ease,
      border-color 120ms ease,
      color 120ms ease;
  }
  .cov-filter-chip:hover {
    background: color-mix(in srgb, var(--text) 8%, transparent);
    color: var(--text);
  }
  .cov-filter-chip:focus-visible {
    outline: 2px solid color-mix(in srgb, color-mix(in srgb, var(--accent) 45%, transparent) 60%, transparent);
    outline-offset: 2px;
  }
  .cov-filter-chip.active {
    background: color-mix(in srgb, var(--accent) 18%, transparent);
    border-color: color-mix(in srgb, color-mix(in srgb, var(--accent) 45%, transparent) 42%, transparent);
    color: var(--accent-text);
  }
  .cov-filter-summary {
    font-size: 11px;
    color: var(--text);
    margin-left: 4px;
    /* push to next visual cluster on flex-wrap */
    flex: 0 0 auto;
  }
  .cov-filter-clear {
    font-family: inherit;
    font-size: 11px;
    padding: 3px 8px;
    border-radius: 6px;
    background: transparent;
    border: 1px solid var(--border);
    color: var(--text);
    cursor: pointer;
    margin-left: auto;
  }
  .cov-filter-clear:hover {
    background: color-mix(in srgb, var(--text) 6%, transparent);
    color: var(--text);
  }
  /* Filtered list gets a subtle accent rail on the left so a user
     glancing at the panel knows the list isn't the full chain. */
  .cov-list.filtered {
    border-left: 2px solid color-mix(in srgb, color-mix(in srgb, var(--accent) 45%, transparent) 38%, transparent);
    padding-left: 6px;
  }
  /* Empty state when the filter has no matching rules — explains
     what's happening + gives the clear-filter affordance inline. */
  .cov-empty-filter {
    padding: 10px 12px;
    background: color-mix(in srgb, var(--text) 3%, transparent);
    border: 1px dashed var(--border);
    border-radius: 6px;
    font-size: 12px;
    color: var(--text);
    margin-bottom: 8px;
  }
  .cov-empty-filter .link {
    background: none;
    border: none;
    color: var(--accent-text);
    cursor: pointer;
    padding: 0;
    font: inherit;
    text-decoration: underline;
  }
  .cov-empty-filter .link:hover {
    color: var(--accent-text);
  }

  /* Slice 127 — Export popover anchor + menu. Same shape as the
     drilldown popover Export… affordance but lives on the coverage
     section's action row (cov-actions). The anchor is position:
     relative so the absolute-positioned menu lands right-aligned to
     the trigger; menu z-index sits above the drilldown popover so
     the user can layer them. */
  .cov-export-anchor {
    position: relative;
    display: inline-block;
  }
  .cov-export-menu {
    position: absolute;
    top: calc(100% + 4px);
    right: 0;
    z-index: 12;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 4px;
    background: rgba(20, 24, 36, 0.96);
    border: 1px solid var(--border);
    border-radius: 8px;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.4);
    min-width: 160px;
  }
  .cov-export-menu button {
    background: transparent;
    color: var(--text);
    border: 1px solid transparent;
    border-radius: 6px;
    padding: 6px 10px;
    text-align: left;
    font-size: 12px;
    cursor: pointer;
  }
  .cov-export-menu button:hover {
    background: color-mix(in srgb, var(--accent) 14%, transparent);
    border-color: color-mix(in srgb, var(--accent) 32%, transparent);
  }
  .cov-export-menu button:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }
  .cov-export-toast {
    margin: 0 0 8px;
    padding: 6px 10px;
    font-size: 11px;
    color: var(--success);
    background: color-mix(in srgb, var(--success) 10%, transparent);
    border: 1px solid color-mix(in srgb, var(--success) 22%, transparent);
    border-radius: 6px;
    font-variant-numeric: tabular-nums;
    animation: cov-export-toast-fade-in 0.16s ease-out;
  }
  @keyframes cov-export-toast-fade-in {
    from { opacity: 0; transform: translateY(-2px); }
    to   { opacity: 1; transform: translateY(0); }
  }
  /* Slice 147 — Undo affordance row.
   * Wraps the cov-export-toast + the Undo button (or stale badge)
   * in a single flex row so the button anchors to the toast's
   * right edge with consistent spacing. The toast still carries
   * its own margin-bottom (the row inherits it via the toast's
   * own box). */
  .cov-toast-row {
    display: flex;
    align-items: stretch;
    gap: 6px;
    margin-bottom: 8px;
  }
  .cov-toast-row .cov-export-toast {
    flex: 1 1 auto;
    margin: 0;
  }
  .cov-undo-btn {
    flex: 0 0 auto;
    padding: 0 12px;
    font-size: 11px;
    font-weight: 600;
    color: var(--success);
    background: color-mix(in srgb, var(--success) 14%, transparent);
    border: 1px solid color-mix(in srgb, var(--success) 32%, transparent);
    border-radius: 6px;
    cursor: pointer;
    font-variant-numeric: tabular-nums;
    transition: transform 0.12s ease, background 0.12s ease, border-color 0.12s ease;
    animation: cov-export-toast-fade-in 0.18s ease-out;
  }
  .cov-undo-btn:hover {
    background: color-mix(in srgb, var(--success) 22%, transparent);
    border-color: color-mix(in srgb, var(--success) 48%, transparent);
    transform: translateY(-1px);
  }
  .cov-undo-btn:active {
    transform: translateY(0);
    background: color-mix(in srgb, var(--success) 30%, transparent);
  }
  .cov-undo-btn:focus-visible {
    outline: 2px solid color-mix(in srgb, var(--success) 60%, transparent);
    outline-offset: 1px;
  }
  .cov-undo-btn:disabled {
    opacity: 0.55;
    cursor: progress;
    transform: none;
  }
  .cov-undo-stale {
    flex: 0 0 auto;
    display: inline-flex;
    align-items: center;
    padding: 0 10px;
    font-size: 11px;
    color: var(--warning);
    background: color-mix(in srgb, var(--warning) 8%, transparent);
    border: 1px solid color-mix(in srgb, var(--warning) 24%, transparent);
    border-radius: 6px;
    font-variant-numeric: tabular-nums;
    cursor: help;
    animation: cov-export-toast-fade-in 0.18s ease-out;
  }
  /* Slice 152 — cascade counter chip. Sits to the right of the
   * undo button when the ring has more than one entry; tells the
   * user how many cascading undos remain. Muted blue tint so it
   * reads as informational metadata (not an action). The .full
   * variant deepens the color so an at-capacity ring is
   * visually distinct — the next apply will evict the oldest.
   *
   * Slice 157 (round-32) — chip is now a BUTTON that opens a
   * jump-to-step popover. Button-reset rules below override the
   * default native button appearance; the chip retains its
   * informational pill look but gains hover / focus / pressed-
   * open states. Anchor wrapper (.cov-undo-chip-anchor) lets the
   * popover absolute-position beneath the chip without disturbing
   * the toast-row flex layout. */
  .cov-undo-chip-anchor {
    position: relative;
    display: inline-flex;
  }
  .cov-undo-chip {
    flex: 0 0 auto;
    display: inline-flex;
    align-items: center;
    padding: 0 9px;
    font-size: 10.5px;
    font-weight: 600;
    color: var(--accent-text);
    background: color-mix(in srgb, var(--accent) 8%, transparent);
    border: 1px solid color-mix(in srgb, var(--accent) 22%, transparent);
    border-radius: 6px;
    letter-spacing: 0.02em;
    font-variant-numeric: tabular-nums;
    /* Slice 157 — clickable; pointer cursor + reset native button
       chrome (font, line-height) so the chip looks identical to
       its round-31 <span> form when idle. */
    cursor: pointer;
    font-family: inherit;
    line-height: 18px;
    appearance: none;
    animation: cov-export-toast-fade-in 0.18s ease-out;
    transition: background 0.12s, border-color 0.12s, transform 0.12s;
  }
  .cov-undo-chip:hover {
    background: color-mix(in srgb, var(--accent) 14%, transparent);
    border-color: color-mix(in srgb, var(--accent) 36%, transparent);
    transform: translateY(-1px);
  }
  .cov-undo-chip:focus-visible {
    outline: 2px solid color-mix(in srgb, var(--accent) 50%, transparent);
    outline-offset: 1px;
  }
  .cov-undo-chip:active,
  .cov-undo-chip.open {
    background: color-mix(in srgb, var(--accent) 22%, transparent);
    border-color: color-mix(in srgb, var(--accent) 50%, transparent);
    transform: translateY(0);
  }
  .cov-undo-chip.full {
    color: var(--warning);
    background: color-mix(in srgb, var(--warning) 14%, transparent);
    border-color: color-mix(in srgb, var(--warning) 36%, transparent);
  }
  .cov-undo-chip.full:hover {
    background: color-mix(in srgb, var(--warning) 22%, transparent);
    border-color: color-mix(in srgb, var(--warning) 52%, transparent);
  }
  .cov-undo-chip.full.open {
    background: color-mix(in srgb, var(--warning) 30%, transparent);
    border-color: color-mix(in srgb, var(--warning) 65%, transparent);
  }

  /* Slice 157 — Cascade-jump popover. Anchored beneath the chip
     via .cov-undo-chip-anchor's relative positioning. Same dark
     panel treatment as the fix-it popover for visual consistency,
     but wider (320px) and structured as a list of step rows. */
  .cov-undo-jump-popover {
    position: absolute;
    top: calc(100% + 6px);
    right: 0;
    min-width: 320px;
    max-width: 360px;
    padding: 10px 10px 8px;
    background: rgba(20, 22, 30, 0.97);
    border: 1px solid color-mix(in srgb, var(--accent) 28%, transparent);
    border-radius: 8px;
    box-shadow: 0 6px 22px rgba(0, 0, 0, 0.46);
    z-index: 16;
    animation: cov-export-toast-fade-in 0.16s ease-out;
  }
  .cov-undo-jump-header {
    margin: 0 0 8px;
    font-size: 10px;
    font-weight: 600;
    color: var(--text);
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }
  /* Slice 162 (round-33) — header row containing the ring-health
     copy + Relative/Absolute toggle pill. Flex row so the toggle
     sits flush right and the copy truncates with ellipsis if a
     future copy variant gets long. */
  .cov-undo-jump-header-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-bottom: 8px;
  }
  .cov-undo-jump-header-row .cov-undo-jump-header {
    margin: 0;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* Tiny toggle pill — Rel / Abs alternating. Muted-blue accent
     matches the round-32 cov-undo-chip vocabulary so the toggle
     reads as part of the same surface. */
  .cov-undo-jump-ts-toggle {
    flex: 0 0 auto;
    appearance: none;
    border: 1px solid color-mix(in srgb, var(--accent) 28%, transparent);
    background: color-mix(in srgb, var(--accent) 7%, transparent);
    color: var(--accent-text);
    padding: 2px 8px;
    border-radius: 5px;
    font-size: 10px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    cursor: pointer;
    transition: background-color 0.12s ease, border-color 0.12s ease,
                color 0.12s ease;
  }
  .cov-undo-jump-ts-toggle:hover {
    background: color-mix(in srgb, var(--accent) 13%, transparent);
    border-color: color-mix(in srgb, var(--accent) 42%, transparent);
    color: var(--accent-text);
  }
  .cov-undo-jump-ts-toggle:focus-visible {
    outline: 2px solid color-mix(in srgb, var(--accent) 55%, transparent);
    outline-offset: 1px;
  }
  /* Absolute-mode age column gets a touch more horizontal room (the
     "Today HH:MM" / "Apr 15 2025, HH:MM" strings are longer than
     "12s ago") + tabular numerics for clean alignment. */
  .cov-undo-jump-age.abs {
    font-variant-numeric: tabular-nums;
    flex: 0 0 auto;
    color: var(--text);
  }
  .cov-undo-jump-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .cov-undo-jump-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 6px 8px;
    background: color-mix(in srgb, var(--text) 2.5%, transparent);
    border: 1px solid var(--border);
    border-radius: 6px;
    transition: background 0.1s, border-color 0.1s;
  }
  .cov-undo-jump-row:hover {
    background: color-mix(in srgb, var(--text) 5%, transparent);
    border-color: var(--border);
  }
  .cov-undo-jump-row.active {
    border-color: color-mix(in srgb, var(--success) 36%, transparent);
    background: color-mix(in srgb, var(--success) 8%, transparent);
  }
  /* Slice 160 (round-33) — keyboard-focused row gets a stronger
     hint than :hover (the user is driving from the keyboard now;
     hover state would be misleading). Muted blue accent matches
     the .cov-undo-jump-btn focus-visible ring. */
  .cov-undo-jump-row.focused {
    background: color-mix(in srgb, var(--accent) 7%, transparent);
    border-color: color-mix(in srgb, var(--accent) 32%, transparent);
    box-shadow: 0 0 0 1px color-mix(in srgb, var(--accent) 16%, transparent) inset;
  }
  .cov-undo-jump-meta {
    display: flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
    flex: 1 1 auto;
  }
  .cov-undo-jump-step {
    flex: 0 0 auto;
    font-size: 10px;
    font-weight: 600;
    color: var(--text);
    letter-spacing: 0.04em;
    font-variant-numeric: tabular-nums;
    text-transform: uppercase;
  }
  .cov-undo-jump-label {
    flex: 1 1 auto;
    font-size: 12px;
    color: var(--text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .cov-undo-jump-age {
    flex: 0 0 auto;
    font-size: 10px;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
  .cov-undo-jump-btn {
    flex: 0 0 auto;
    appearance: none;
    background: color-mix(in srgb, var(--accent) 18%, transparent);
    color: var(--accent-text);
    border: 1px solid color-mix(in srgb, var(--accent) 42%, transparent);
    border-radius: 5px;
    font-size: 11px;
    font-weight: 500;
    padding: 3px 9px;
    cursor: pointer;
    transition: background 0.1s, border-color 0.1s, transform 0.1s;
  }
  .cov-undo-jump-btn:hover:not(:disabled) {
    background: color-mix(in srgb, var(--accent) 30%, transparent);
    border-color: color-mix(in srgb, var(--accent) 58%, transparent);
    transform: translateY(-1px);
  }
  .cov-undo-jump-btn:focus-visible {
    outline: 2px solid color-mix(in srgb, var(--accent) 55%, transparent);
    outline-offset: 1px;
  }
  .cov-undo-jump-btn:disabled {
    opacity: 0.5;
    cursor: progress;
    transform: none;
  }
  .cov-undo-jump-active {
    flex: 0 0 auto;
    font-size: 10px;
    font-weight: 600;
    color: var(--success);
    padding: 3px 8px;
    background: color-mix(in srgb, var(--success) 12%, transparent);
    border: 1px solid color-mix(in srgb, var(--success) 32%, transparent);
    border-radius: 5px;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    cursor: help;
  }
  .cov-undo-jump-stale {
    flex: 0 0 auto;
    font-size: 10px;
    font-weight: 600;
    color: var(--warning);
    padding: 3px 8px;
    background: color-mix(in srgb, var(--warning) 8%, transparent);
    border: 1px solid color-mix(in srgb, var(--warning) 28%, transparent);
    border-radius: 5px;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    cursor: help;
  }
  .cov-undo-jump-noop {
    flex: 0 0 auto;
    font-size: 10px;
    font-weight: 600;
    color: var(--text);
    padding: 3px 8px;
    background: color-mix(in srgb, var(--text) 4%, transparent);
    border: 1px solid var(--border);
    border-radius: 5px;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    cursor: help;
  }

  /* Slice 160 (round-33) — keyboard-shortcut hint footer for the
     cascade-jump popover. Surfaces the chord vocabulary inline so a
     user who opened the popover via Cmd-Shift-Z immediately learns
     the rest of the gesture vocabulary (arrows / Enter / Cmd-Shift-Z
     to jump oldest / Esc to close) without leaving the chain editor.
     Mute-on-mute styling so the hint reads as "ambient help" rather
     than a status bar. */
  .cov-undo-jump-kbd-hint {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 14px;
    margin-top: 8px;
    padding-top: 8px;
    border-top: 1px solid var(--border);
    font-size: 10px;
    color: var(--text);
    letter-spacing: 0.02em;
  }
  .cov-undo-jump-kbd-pair {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .cov-undo-jump-kbd-pair kbd {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 16px;
    height: 16px;
    padding: 0 4px;
    font-family: ui-monospace, SFMono-Regular, "SF Mono", Menlo, monospace;
    font-size: 10px;
    font-weight: 600;
    color: var(--text);
    background: color-mix(in srgb, var(--text) 6%, transparent);
    border: 1px solid var(--border);
    border-radius: 3px;
    box-shadow: 0 1px 0 rgba(0, 0, 0, 0.4);
  }

  .cov-error {
    margin-bottom: 8px;
    padding: 6px 10px;
    background: color-mix(in srgb, var(--danger) 14%, transparent);
    border: 1px solid color-mix(in srgb, color-mix(in srgb, var(--danger) 45%, transparent) 38%, transparent);
    color: var(--danger);
    border-radius: 6px;
    font-size: 12px;
  }
  .cov-empty {
    padding: 18px 12px;
    text-align: center;
    font-size: 12px;
    color: var(--text);
  }
  .cov-empty code {
    font-family: ui-monospace, SFMono-Regular, monospace;
    background: color-mix(in srgb, var(--text) 6%, transparent);
    padding: 1px 5px;
    border-radius: 4px;
  }

  .cov-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .cov-row-wrap {
    list-style: none;
    display: flex;
    flex-direction: column;
  }
  .cov-row {
    display: grid;
    grid-template-columns: minmax(180px, 22%) 1fr auto;
    align-items: center;
    gap: 12px;
    padding: 8px 10px;
    border-radius: 8px;
    background: color-mix(in srgb, var(--text) 2%, transparent);
    border: 1px solid transparent;
    transition: background 120ms, border-color 120ms;
    /* Button reset so .cov-row reads like a row, not a button. */
    width: 100%;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .cov-row:hover { background: color-mix(in srgb, var(--text) 4%, transparent); }
  .cov-row:focus-visible {
    outline: none;
    border-color: color-mix(in srgb, var(--accent) 55%, transparent);
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 18%, transparent);
  }
  .cov-row.open {
    background: color-mix(in srgb, var(--accent) 8%, transparent);
    border-color: color-mix(in srgb, var(--accent) 32%, transparent);
  }
  .cov-row.dead {
    border-color: color-mix(in srgb, color-mix(in srgb, var(--danger) 45%, transparent) 40%, transparent);
    background: color-mix(in srgb, var(--danger) 6%, transparent);
  }
  .cov-row.dead.open {
    border-color: color-mix(in srgb, color-mix(in srgb, var(--danger) 45%, transparent) 70%, transparent);
    background: color-mix(in srgb, var(--danger) 12%, transparent);
  }

  /* ── Slice 137 — dead-rule fix-it pill + confirm popover ───────── */
  /* The anchor wraps the pill + popover so the popover stays
     positioned relative to the pill (right-anchored against the
     cov-row's top-right corner). The pill sits as a SIBLING of the
     cov-row <button> (HTML doesn't allow nested buttons) at the
     end of the row-wrap, floated above the row's lower-right edge
     via negative margin so it visually overlays without disturbing
     the row's grid columns. */
  .cov-fixit-anchor {
    position: relative;
    align-self: flex-end;
    margin: -28px 10px 4px 0;
    z-index: 11;
  }
  .cov-fixit-pill {
    font-size: 10px;
    padding: 3px 8px;
    border-radius: 999px;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    cursor: pointer;
    background: color-mix(in srgb, var(--text) 8%, transparent);
    color: var(--text);
    border: 1px solid var(--border-strong);
    font-variant-numeric: tabular-nums;
    transition: transform 80ms, background 120ms, border-color 120ms;
  }
  .cov-fixit-pill:hover:not(:disabled) {
    transform: translateY(-1px);
  }
  .cov-fixit-pill:focus-visible {
    outline: none;
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 32%, transparent);
  }
  .cov-fixit-pill:disabled {
    cursor: not-allowed;
    opacity: 0.5;
  }
  /* Confidence-tier color tints. The pill is the user's primary
     trust signal — green reads "yes, click this", orange reads
     "structurally right but think first", muted reads "aggressive
     fallback, double-check". */
  .cov-fixit-pill.conf-high {
    background: color-mix(in srgb, var(--success) 22%, transparent);
    color: var(--success);
    border-color: color-mix(in srgb, color-mix(in srgb, var(--success) 45%, transparent) 55%, transparent);
  }
  .cov-fixit-pill.conf-medium {
    background: color-mix(in srgb, var(--warning) 22%, transparent);
    color: var(--warning);
    border-color: color-mix(in srgb, color-mix(in srgb, var(--warning) 45%, transparent) 55%, transparent);
  }
  .cov-fixit-pill.conf-low {
    background: color-mix(in srgb, var(--text) 6%, transparent);
    color: var(--text);
    border-color: var(--border-strong);
  }
  .cov-fixit-pill.open {
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.22);
  }
  /* Popover anchored beneath the pill. Uses absolute positioning
     against the .cov-fixit-anchor so the popover floats over the
     coverage list without disturbing the row layout. */
  .cov-fixit-popover {
    position: absolute;
    top: calc(100% + 4px);
    right: 0;
    width: 280px;
    padding: 10px 12px;
    background: rgba(20, 22, 30, 0.96);
    border: 1px solid var(--border);
    border-radius: 8px;
    box-shadow: 0 6px 20px rgba(0, 0, 0, 0.42);
    z-index: 14;
    animation: cov-export-toast-fade-in 0.14s ease-out;
  }
  .cov-fixit-popover.conf-high {
    border-color: color-mix(in srgb, color-mix(in srgb, var(--success) 45%, transparent) 38%, transparent);
  }
  .cov-fixit-popover.conf-medium {
    border-color: color-mix(in srgb, color-mix(in srgb, var(--warning) 45%, transparent) 38%, transparent);
  }
  .cov-fixit-popover.conf-low {
    border-color: var(--border-strong);
  }
  .cov-fixit-copy {
    margin: 0 0 4px;
    font-size: 12px;
    color: var(--text);
    line-height: 1.35;
  }
  .cov-fixit-tone {
    margin: 0 0 10px;
    font-size: 10px;
    color: var(--text);
    line-height: 1.3;
  }
  .cov-fixit-actions {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
  }
  .cov-fixit-cancel,
  .cov-fixit-apply {
    font-size: 11px;
    padding: 4px 10px;
    border-radius: 5px;
    cursor: pointer;
    transition: background 100ms, border-color 100ms;
  }
  .cov-fixit-cancel {
    background: transparent;
    color: var(--text);
    border: 1px solid var(--border);
  }
  .cov-fixit-cancel:hover {
    color: var(--text);
    border-color: var(--border-strong);
  }
  .cov-fixit-apply {
    background: color-mix(in srgb, var(--accent) 22%, transparent);
    color: var(--accent-text);
    border: 1px solid color-mix(in srgb, var(--accent) 50%, transparent);
  }
  .cov-fixit-apply:hover:not(:disabled) {
    background: color-mix(in srgb, var(--accent) 34%, transparent);
  }
  .cov-fixit-apply:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  /* Slice 142 — Fix-all batch button + popover. Anchored next to
     the chain-health chip; the popover uses the same dark-panel
     treatment as the per-row fix-it popover but is wider (380px)
     to hold the per-proposal preview list. */
  .cov-fixall-anchor {
    position: relative;
    display: inline-flex;
  }
  .cov-fixall-btn {
    appearance: none;
    background: color-mix(in srgb, var(--text) 5%, transparent);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: 999px;
    padding: 2px 9px;
    font-size: 11px;
    font-weight: 500;
    letter-spacing: 0.02em;
    cursor: pointer;
    transition: background 0.12s, border-color 0.12s, transform 0.12s;
    margin-left: 4px;
  }
  .cov-fixall-btn:hover:not(:disabled) {
    transform: translateY(-1px);
    background: color-mix(in srgb, var(--text) 8%, transparent);
  }
  .cov-fixall-btn:focus-visible {
    outline: 2px solid color-mix(in srgb, var(--accent) 70%, transparent);
    outline-offset: 2px;
  }
  .cov-fixall-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .cov-fixall-btn.conf-high {
    background: color-mix(in srgb, var(--success) 16%, transparent);
    border-color: color-mix(in srgb, var(--success) 45%, transparent);
    color: var(--success);
  }
  .cov-fixall-btn.conf-medium {
    background: color-mix(in srgb, var(--warning) 16%, transparent);
    border-color: color-mix(in srgb, var(--warning) 45%, transparent);
    color: var(--warning);
  }
  .cov-fixall-btn.conf-low {
    background: color-mix(in srgb, var(--text) 6%, transparent);
    border-color: var(--border-strong);
    color: var(--text);
  }
  .cov-fixall-btn.open {
    box-shadow: inset 0 1px 0 rgba(0, 0, 0, 0.35);
  }
  .cov-fixall-popover {
    position: absolute;
    top: calc(100% + 6px);
    left: 0;
    z-index: 25;
    width: 380px;
    background: var(--bg-2);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 12px 14px 10px;
    box-shadow: 0 14px 40px rgba(0, 0, 0, 0.4);
    animation: cov-export-toast-fade-in 0.14s ease-out;
  }
  .cov-fixall-popover.conf-high {
    border-color: color-mix(in srgb, var(--success) 40%, transparent);
  }
  .cov-fixall-popover.conf-medium {
    border-color: color-mix(in srgb, var(--warning) 40%, transparent);
  }
  .cov-fixall-popover.conf-low {
    border-color: var(--border-strong);
  }
  .cov-fixall-header {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin: 0 0 8px 0;
  }
  .cov-fixall-breakdown {
    font-size: 12.5px;
    color: var(--text);
    font-weight: 500;
  }
  .cov-fixall-tone {
    font-size: 11px;
    color: var(--text);
  }
  .cov-fixall-list {
    list-style: none;
    margin: 0 0 10px 0;
    padding: 6px 0;
    border-top: 1px solid var(--border);
    border-bottom: 1px solid var(--border);
    max-height: 180px;
    overflow-y: auto;
  }
  .cov-fixall-item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 0;
    font-size: 11.5px;
    color: var(--text);
  }
  .cov-fixall-dot {
    flex: 0 0 auto;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: color-mix(in srgb, var(--text) 8%, transparent);
  }
  .cov-fixall-dot.conf-high {
    background: var(--success);
  }
  .cov-fixall-dot.conf-medium {
    background: var(--warning);
  }
  .cov-fixall-dot.conf-low {
    background: color-mix(in srgb, var(--text) 8%, transparent);
  }
  .cov-fixall-copy {
    flex: 1 1 auto;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .cov-fixall-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  .cov-fixall-cancel,
  .cov-fixall-apply {
    appearance: none;
    border-radius: 6px;
    padding: 4px 11px;
    font-size: 11.5px;
    cursor: pointer;
  }
  .cov-fixall-cancel {
    background: transparent;
    color: var(--text);
    border: 1px solid var(--border-strong);
  }
  .cov-fixall-cancel:hover {
    background: color-mix(in srgb, var(--text) 5%, transparent);
    color: var(--text);
  }
  .cov-fixall-apply {
    background: color-mix(in srgb, var(--accent) 22%, transparent);
    color: var(--accent-text);
    border: 1px solid color-mix(in srgb, var(--accent) 50%, transparent);
  }
  .cov-fixall-apply:hover:not(:disabled) {
    background: color-mix(in srgb, var(--accent) 34%, transparent);
  }
  .cov-fixall-apply:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }
  .cov-row.fallthrough {
    margin-top: 6px;
    background: color-mix(in srgb, var(--text) 1.5%, transparent);
    border-top: 1px dashed var(--border);
    border-radius: 0;
    padding-top: 10px;
  }
  .cov-row.fallthrough.open {
    background: color-mix(in srgb, var(--accent) 6%, transparent);
    border-color: color-mix(in srgb, var(--accent) 28%, transparent);
    border-radius: 0 0 8px 8px;
    border-top-style: solid;
  }

  .cov-name {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .cov-idx {
    font-family: ui-monospace, SFMono-Regular, monospace;
    font-size: 11px;
    color: var(--text);
    min-width: 22px;
  }
  .cov-rname {
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .cov-chip {
    font-size: 10px;
    padding: 2px 6px;
    border-radius: 4px;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    white-space: nowrap;
  }
  .cov-chip.dead {
    background: color-mix(in srgb, var(--danger) 28%, transparent);
    color: var(--warning);
    border: 1px solid color-mix(in srgb, color-mix(in srgb, var(--danger) 45%, transparent) 55%, transparent);
  }
  .cov-chip.shadow {
    background: color-mix(in srgb, var(--warning) 22%, transparent);
    color: var(--warning);
    border: 1px solid color-mix(in srgb, color-mix(in srgb, var(--warning) 45%, transparent) 45%, transparent);
  }
  .cov-chip.zero {
    background: color-mix(in srgb, var(--bg-2) 8%, transparent);
    color: var(--text);
    border: 1px solid color-mix(in srgb, var(--border) 15%, transparent);
  }

  .cov-bar {
    position: relative;
    height: 12px;
    background: color-mix(in srgb, var(--text) 5%, transparent);
    border-radius: 6px;
    overflow: hidden;
  }
  .cov-bar-would,
  .cov-bar-first,
  .cov-bar-fall {
    position: absolute;
    top: 0;
    left: 0;
    bottom: 0;
    transition: width 220ms ease-out;
    border-radius: 6px;
  }
  .cov-bar-would {
    background: color-mix(in srgb, var(--accent) 22%, transparent);
  }
  .cov-bar-first {
    background: color-mix(in srgb, var(--accent) 75%, transparent);
  }
  .cov-bar-fall {
    background: color-mix(in srgb, var(--bg-3) 35%, transparent);
  }
  .cov-row.dead .cov-bar-would {
    background: color-mix(in srgb, var(--danger) 24%, transparent);
  }

  .cov-counts {
    font-family: ui-monospace, SFMono-Regular, monospace;
    font-size: 12px;
    color: var(--text);
    white-space: nowrap;
    min-width: 64px;
    text-align: right;
  }
  .cov-num.would {
    color: var(--text);
  }
  .cov-num.fall {
    color: var(--text);
  }
  .cov-sep {
    color: var(--text);
    margin: 0 2px;
  }

  .cov-legend {
    margin: 10px 2px 0;
    font-size: 11px;
    color: var(--text);
    line-height: 1.5;
  }
  .cov-legend strong {
    color: var(--warning);
    font-weight: 600;
  }

  .cov-chev {
    display: inline-block;
    width: 12px;
    margin-left: 8px;
    color: var(--text);
    transition: color 120ms;
  }
  .cov-row.open .cov-chev,
  .cov-row:hover .cov-chev {
    color: var(--text);
  }

  /* ── Slice 86 — drilldown popover ─────────────────────────────── */
  .cov-drilldown {
    margin: 0 6px 6px;
    padding: 10px 12px 12px;
    background: color-mix(in srgb, var(--accent) 4.5%, transparent);
    border: 1px solid color-mix(in srgb, var(--accent) 18%, transparent);
    border-top: none;
    border-radius: 0 0 8px 8px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .drill-head {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 12px;
    flex-wrap: wrap;
  }
  .drill-title {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .drill-title strong {
    font-size: 12px;
    font-weight: 600;
    color: var(--text);
  }
  .drill-sub {
    font-size: 11px;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
  .drill-actions {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .drill-cap {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    color: var(--text);
  }
  .drill-cap input {
    width: 56px;
    padding: 3px 5px;
    background: color-mix(in srgb, var(--text) 5%, transparent);
    border: 1px solid var(--border);
    border-radius: 4px;
    color: inherit;
    font: inherit;
    font-size: 11px;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .drill-cap input:focus {
    outline: none;
    border-color: color-mix(in srgb, var(--accent) 50%, transparent);
  }
  .ghost.mini {
    padding: 3px 9px;
    font-size: 11px;
  }
  .drill-error {
    margin: 0;
    padding: 6px 10px;
    font-size: 11px;
    color: var(--danger);
    background: color-mix(in srgb, var(--danger) 10%, transparent);
    border-radius: 4px;
  }
  .drill-export-toast {
    margin: 0;
    padding: 6px 10px;
    font-size: 11px;
    color: var(--success);
    background: color-mix(in srgb, var(--success) 10%, transparent);
    border: 1px solid color-mix(in srgb, var(--success) 22%, transparent);
    border-radius: 4px;
    font-variant-numeric: tabular-nums;
    animation: drill-toast-fade-in 0.16s ease-out;
  }
  @keyframes drill-toast-fade-in {
    from { opacity: 0; transform: translateY(-2px); }
    to { opacity: 1; transform: translateY(0); }
  }
  .drill-loading,
  .drill-empty {
    margin: 4px 0 0;
    font-size: 11px;
    color: var(--text);
    line-height: 1.5;
  }
  .drill-list {
    list-style: none;
    margin: 4px 0 0;
    padding: 0;
    max-height: 260px;
    overflow-y: auto;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: color-mix(in srgb, var(--text) 5%, transparent);
  }
  .drill-item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 5px 10px;
    font-family: ui-monospace, SFMono-Regular, monospace;
    font-size: 11.5px;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    border-bottom: 1px solid var(--border);
  }
  .drill-item:last-child { border-bottom: none; }
  .drill-item:hover { background: color-mix(in srgb, var(--text) 3%, transparent); }
  .drill-glyph {
    color: var(--accent-text);
    flex-shrink: 0;
    width: 10px;
  }
  .drill-fname {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .drill-trunc {
    margin: 4px 0 0;
    font-size: 11px;
    color: var(--text);
    font-style: italic;
  }

  .ghost.active {
    background: color-mix(in srgb, var(--accent) 18%, transparent);
    border-color: color-mix(in srgb, var(--accent) 42%, transparent);
  }
</style>
