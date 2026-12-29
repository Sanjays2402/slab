<script lang="ts">
  // v3.24.0 "Stack Pro" — three-way PDF compare.
  //
  // Pick a common-ancestor `base` PDF plus two divergent revisions (`mine`,
  // `theirs`). The backend runs two 2-way diffs against the base and merges
  // them into a `ThreeWayDiff` where every base line is classified
  // Unchanged / MineOnly / TheirsOnly / BothAgree / Conflict.
  //
  // Litera Compare charges $400/seat/yr for this exact feature. Adobe
  // Acrobat doesn't ship 3-way at all. We do, free + offline.

  import { invoke } from "@tauri-apps/api/core";
  import { open, save } from "$lib/dialog";
  import { idle, basename, type CmdResult, type Status } from "$lib/types";

  // --- Backend DTOs (mirror src-tauri/src/pdf/diff3.rs) ---
  type ThreeWayKind =
    | "unchanged"
    | "mineonly"
    | "theirsonly"
    | "bothagree"
    | "conflict";
  type ThreeWayLine = {
    kind: ThreeWayKind;
    base_line: number | null;
    mine_line: number | null;
    theirs_line: number | null;
    base_text: string;
    mine_text: string | null;
    theirs_text: string | null;
  };
  type ThreeWaySummary = {
    unchanged: number;
    mine_only: number;
    theirs_only: number;
    both_agree: number;
    conflicts: number;
  };
  type ThreeWayPage = {
    page: number;
    lines: ThreeWayLine[];
    summary: ThreeWaySummary;
  };
  type ThreeWayDiff = {
    base_path: string;
    mine_path: string;
    theirs_path: string;
    pages: ThreeWayPage[];
    total: ThreeWaySummary;
  };

  // serde produces "mineonly"/"theirsonly"/"bothagree" lowercased (rename_all
  // = "lowercase"); we normalise the type alias to match.

  let basePath = $state<string | null>(null);
  let minePath = $state<string | null>(null);
  let theirsPath = $state<string | null>(null);
  let status = $state<Status>(idle);
  let diff = $state<ThreeWayDiff | null>(null);
  let filter = $state<"all" | "conflicts">("all");
  // Track user picks for conflict resolution (purely UI state for the
  // upcoming export step — Task 5).
  let resolutions = $state<Record<string, "mine" | "theirs">>({});

  async function pickPdf(): Promise<string | null> {
    const picked = await open({
      multiple: false,
      filters: [{ name: "PDF", extensions: ["pdf"] }],
    });
    return typeof picked === "string" ? picked : null;
  }

  async function pickBase() {
    const p = await pickPdf();
    if (p) {
      basePath = p;
      diff = null;
      resolutions = {};
      merged = null;
      status = idle;
    }
  }
  async function pickMine() {
    const p = await pickPdf();
    if (p) {
      minePath = p;
      diff = null;
      resolutions = {};
      merged = null;
      status = idle;
    }
  }
  async function pickTheirs() {
    const p = await pickPdf();
    if (p) {
      theirsPath = p;
      diff = null;
      resolutions = {};
      merged = null;
      status = idle;
    }
  }

  function clearAll() {
    basePath = null;
    minePath = null;
    theirsPath = null;
    diff = null;
    resolutions = {};
    status = idle;
  }

  async function runCompare() {
    if (!basePath || !minePath || !theirsPath) {
      status = {
        kind: "err",
        msg: "Pick a base PDF, a 'mine' PDF, and a 'theirs' PDF first.",
      };
      return;
    }
    status = { kind: "working", msg: "Three-way comparing…" };
    diff = null;
    resolutions = {};
    try {
      const res = await invoke<CmdResult<ThreeWayDiff>>("slab_diff3_pdfs", {
        base: basePath,
        mine: minePath,
        theirs: theirsPath,
      });
      if (res.kind === "ok") {
        diff = res.value;
        const t = res.value.total;
        const parts: string[] = [];
        if (t.conflicts > 0) parts.push(`⚠ ${t.conflicts} conflict${t.conflicts === 1 ? "" : "s"}`);
        if (t.mine_only > 0) parts.push(`◆ ${t.mine_only} mine-only`);
        if (t.theirs_only > 0) parts.push(`◇ ${t.theirs_only} theirs-only`);
        if (t.both_agree > 0) parts.push(`✓ ${t.both_agree} agree`);
        const summary =
          parts.length === 0
            ? `${t.unchanged} unchanged · no divergences`
            : `${parts.join(" · ")} · ${t.unchanged} unchanged`;
        status = {
          kind: "ok",
          msg: `${res.value.pages.length} page(s) · ${summary}`,
        };
      } else {
        status = { kind: "err", msg: res.message };
      }
    } catch (e) {
      status = { kind: "err", msg: String(e) };
    }
  }

  function visiblePages(d: ThreeWayDiff): ThreeWayPage[] {
    if (filter === "all") return d.pages;
    return d.pages.filter((p) => p.summary.conflicts > 0);
  }

  function visibleLines(p: ThreeWayPage): ThreeWayLine[] {
    if (filter === "all") return p.lines;
    return p.lines.filter((l) => l.kind === "conflict");
  }

  function kindLabel(k: ThreeWayKind): string {
    switch (k) {
      case "unchanged":
        return "=";
      case "mineonly":
        return "M";
      case "theirsonly":
        return "T";
      case "bothagree":
        return "✓";
      case "conflict":
        return "⚠";
    }
  }

  function resolutionKey(pageIdx: number, lineIdx: number): string {
    return `${pageIdx}:${lineIdx}`;
  }

  function chooseMine(pageIdx: number, lineIdx: number) {
    resolutions = { ...resolutions, [resolutionKey(pageIdx, lineIdx)]: "mine" };
  }
  function chooseTheirs(pageIdx: number, lineIdx: number) {
    resolutions = {
      ...resolutions,
      [resolutionKey(pageIdx, lineIdx)]: "theirs",
    };
  }

  let conflictCount = $derived(diff ? diff.total.conflicts : 0);
  let resolvedCount = $derived(Object.keys(resolutions).length);

  // v3.24.0 "Stack Pro" — Task 5 down-payment. The backend already exposes
  // slab_diff3_materialize which returns the merged text per page given the
  // three PDFs + the user's resolution picks. We let the user preview that
  // merged text in-app before the final PDF exporter lands.
  type MergedTextLine = {
    page: number;
    line_idx: number;
    text: string;
    source: "base" | "mine" | "theirs" | "agreed";
    was_conflict: boolean;
  };
  type MergedTextPage = { page: number; lines: MergedTextLine[] };
  type MergedText = {
    pages: MergedTextPage[];
    unresolved_conflicts: number;
    total_lines: number;
  };
  let merged = $state<MergedText | null>(null);
  let materializing = $state(false);

  async function materializeMerged() {
    if (!basePath || !minePath || !theirsPath) return;
    materializing = true;
    try {
      const entries = Object.entries(resolutions).map(([key, choice]) => {
        const [pageIdx, lineIdx] = key.split(":").map((n) => Number.parseInt(n, 10));
        return { page_idx: pageIdx, line_idx: lineIdx, choice };
      });
      const res = await invoke<CmdResult<MergedText>>("slab_diff3_materialize", {
        base: basePath,
        mine: minePath,
        theirs: theirsPath,
        resolutions: entries,
      });
      if (res.kind === "ok") {
        merged = res.value;
        status = {
          kind: "ok",
          msg: `Merged preview ready — ${res.value.total_lines} lines, ${res.value.unresolved_conflicts} unresolved.`,
        };
      } else {
        status = { kind: "err", msg: res.message };
      }
    } catch (e) {
      status = { kind: "err", msg: String(e) };
    } finally {
      materializing = false;
    }
  }

  async function copyMergedToClipboard() {
    if (!merged) return;
    const flat = merged.pages
      .map((p) => `--- Page ${p.page} ---\n` + p.lines.map((l) => l.text).join("\n"))
      .join("\n\n");
    try {
      await navigator.clipboard.writeText(flat);
      status = { kind: "ok", msg: `Copied ${merged.total_lines} merged lines to clipboard.` };
    } catch (e) {
      status = { kind: "err", msg: `Copy failed: ${String(e)}` };
    }
  }

  // v3.24.0 "Stack Pro" — Task 6: shareable three-way redline PDF.
  // Bakes the full ThreeWayDiff into a colour-coded 3-column PDF so the
  // recipient doesn't need Slab installed to read it. Litera Compare
  // charges $400/seat/yr for this; we ship it free + offline.
  type Diff3ExportResult = {
    pages: number;
    conflicts: number;
    mine_only: number;
    theirs_only: number;
    both_agree: number;
  };
  let exporting = $state(false);

  async function exportRedlinePdf() {
    if (!basePath || !minePath || !theirsPath) return;
    const out = await save({
      defaultPath: "three-way-redline.pdf",
      filters: [{ name: "PDF", extensions: ["pdf"] }],
    });
    if (!out) return;
    exporting = true;
    status = { kind: "working", msg: "Exporting three-way redline PDF…" };
    try {
      const res = await invoke<CmdResult<Diff3ExportResult>>("slab_diff3_export_pdf", {
        base: basePath,
        mine: minePath,
        theirs: theirsPath,
        output: out,
      });
      if (res.kind === "ok") {
        status = {
          kind: "ok",
          msg: `Exported ${res.value.pages}-page redline · ${res.value.conflicts} conflicts highlighted.`,
        };
      } else {
        status = { kind: "err", msg: res.message };
      }
    } catch (e) {
      status = { kind: "err", msg: String(e) };
    } finally {
      exporting = false;
    }
  }

</script>

<section class="diff3-panel">
  <header>
    <h1 class="tool-title">Three-way Compare <span class="tool-tag">Stack Pro</span></h1>
    <p class="subtitle">
      Drop a common ancestor PDF plus two divergent revisions. Slab classifies
      every base line as unchanged, mine-only, theirs-only, agreement, or
      conflict — the feature Litera Compare charges $400/seat/yr for.
    </p>
  </header>

  <div class="pickers">
    <div class="picker">
      <label for="d3-l1">Base (common ancestor)</label>
      <div class="row">
        <button id="d3-l1" class="ghost" onclick={pickBase}>
          {basePath ? basename(basePath) : "Pick base PDF…"}
        </button>
      </div>
    </div>
    <div class="picker">
      <label for="d3-l2">Mine</label>
      <div class="row">
        <button id="d3-l2" class="ghost" onclick={pickMine}>
          {minePath ? basename(minePath) : "Pick mine PDF…"}
        </button>
      </div>
    </div>
    <div class="picker">
      <label for="d3-l3">Theirs</label>
      <div class="row">
        <button id="d3-l3" class="ghost" onclick={pickTheirs}>
          {theirsPath ? basename(theirsPath) : "Pick theirs PDF…"}
        </button>
      </div>
    </div>
  </div>

  <div class="actions">
    <button
      class="primary"
      onclick={runCompare}
      disabled={!basePath || !minePath || !theirsPath || status.kind === "working"}
    >
      {status.kind === "working" ? "Comparing…" : "Run three-way compare"}
    </button>
    <button class="ghost" onclick={clearAll} disabled={status.kind === "working"}>
      Clear
    </button>
    {#if diff}
      <label class="filter">
        <input
          type="radio"
          name="diff3-filter"
          value="all"
          checked={filter === "all"}
          onchange={() => (filter = "all")}
        />
        All lines
      </label>
      <label class="filter">
        <input
          type="radio"
          name="diff3-filter"
          value="conflicts"
          checked={filter === "conflicts"}
          onchange={() => (filter = "conflicts")}
        />
        Conflicts only
      </label>
    {/if}
  </div>

  {#if status.kind === "err"}
    <p class="err">{status.msg}</p>
  {:else if status.kind === "ok" || status.kind === "working"}
    <p class="status">{status.msg}</p>
  {/if}

  {#if status.kind === "working" && !diff}
    <!-- First-compare skeleton: a three-way compare parses three PDFs and
         aligns them, which takes a beat on large files. Show a three-column
         (base / mine / theirs) shimmer in the merge shape so the panel
         settles instead of sitting on a bare "Comparing…" button. Decorative;
         aria-busy + the working status line carry the state. -->
    <div class="d3-skeleton" aria-busy="true" aria-label="Comparing three documents">
      {#each ["Base", "Mine", "Theirs"] as col (col)}
        <div class="d3-col">
          <span class="d3-bar d3-col-head"></span>
          {#each [92, 70, 84, 60, 76] as w, i (i)}
            <span class="d3-bar d3-line" style="width: {w}%"></span>
          {/each}
        </div>
      {/each}
    </div>
  {/if}

  {#if diff}
    {#if conflictCount > 0}
      <p class="resolve-bar">
        <strong>{resolvedCount}</strong> of <strong>{conflictCount}</strong> conflict{conflictCount === 1 ? "" : "s"}
        resolved.
      </p>
    {/if}

    <div class="merge-actions">
      <button class="primary" onclick={materializeMerged} disabled={materializing}>
        {materializing ? "Building merged preview…" : "Build merged preview"}
      </button>
      <button
        class="primary export-pdf"
        onclick={exportRedlinePdf}
        disabled={exporting || !basePath || !minePath || !theirsPath}
        title="Bake the three-way redline into a shareable PDF (no Slab required to read)"
      >
        {exporting ? "Exporting…" : "Export redline PDF"}
      </button>
      {#if merged}
        <button class="ghost" onclick={copyMergedToClipboard}>
          Copy merged text
        </button>
        <span class="merge-stats">
          {merged.total_lines} lines · {merged.unresolved_conflicts} unresolved
        </span>
      {/if}
    </div>

    {#if merged}
      <details open class="merged-preview">
        <summary>Merged document preview</summary>
        {#each merged.pages as mp (mp.page)}
          <div class="merged-page">
            <h4>Page {mp.page}</h4>
            <ol class="merged-lines">
              {#each mp.lines as ml (ml.line_idx)}
                <li class="merged-line src-{ml.source}" class:was-conflict={ml.was_conflict}>
                  <span class="src-tag">{ml.source}</span>
                  <span class="line-text">{ml.text || "·"}</span>
                </li>
              {/each}
            </ol>
          </div>
        {/each}
      </details>
    {/if}

    {#each visiblePages(diff) as page, pageIdx (page.page)}
      <details open class="page">
        <summary>
          <span class="page-label">Page {page.page}</span>
          <span class="page-summary">
            {#if page.summary.conflicts > 0}
              <span class="chip chip-conflict">⚠ {page.summary.conflicts} conflict{page.summary.conflicts === 1 ? "" : "s"}</span>
            {/if}
            {#if page.summary.mine_only > 0}
              <span class="chip chip-mine">◆ {page.summary.mine_only} mine</span>
            {/if}
            {#if page.summary.theirs_only > 0}
              <span class="chip chip-theirs">◇ {page.summary.theirs_only} theirs</span>
            {/if}
            {#if page.summary.both_agree > 0}
              <span class="chip chip-agree">✓ {page.summary.both_agree} agree</span>
            {/if}
            {#if page.summary.unchanged > 0}
              <span class="chip chip-equal">= {page.summary.unchanged}</span>
            {/if}
          </span>
        </summary>

        <div class="grid-head">
          <div></div>
          <div class="col-h">Base</div>
          <div class="col-h">Mine</div>
          <div class="col-h">Theirs</div>
        </div>

        {#each visibleLines(page) as line, lineIdx (`${pageIdx}-${line.base_line}-${lineIdx}`)}
          <div class="grid-row row-{line.kind}">
            <div class="kind-cell" title={line.kind}>{kindLabel(line.kind)}</div>
            <div class="cell base">{line.base_text || "—"}</div>
            <div class="cell mine">{line.mine_text ?? "—"}</div>
            <div class="cell theirs">{line.theirs_text ?? "—"}</div>
            {#if line.kind === "conflict"}
              <div class="resolve">
                <button
                  class="chip-btn"
                  class:active={resolutions[resolutionKey(pageIdx, lineIdx)] === "mine"}
                  onclick={() => chooseMine(pageIdx, lineIdx)}
                  title="Resolve in favour of Mine"
                >
                  Keep Mine
                </button>
                <button
                  class="chip-btn"
                  class:active={resolutions[resolutionKey(pageIdx, lineIdx)] === "theirs"}
                  onclick={() => chooseTheirs(pageIdx, lineIdx)}
                  title="Resolve in favour of Theirs"
                >
                  Keep Theirs
                </button>
              </div>
            {/if}
          </div>
        {/each}
      </details>
    {/each}
  {/if}
</section>

<style>
  .diff3-panel {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .badge {
    font-size: 11px;
    padding: 2px 8px;
    border-radius: 99px;
    background: color-mix(in srgb, var(--accent) 18%, transparent);
    color: var(--accent-text);
    border: 1px solid color-mix(in srgb, var(--accent) 35%, transparent);
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }
  .hint {
    color: var(--text-2);
    font-size: 13px;
    margin: 0 0 18px;
    max-width: 720px;
  }
  .pickers {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 12px;
    margin-bottom: 14px;
  }
  .picker label {
    display: block;
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-2);
    margin-bottom: 6px;
  }
  .picker .row button {
    width: 100%;
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 14px;
    flex-wrap: wrap;
  }
  .actions .filter {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
    color: var(--text-2);
    margin-left: 8px;
  }
  button.primary {
    padding: 7px 14px;
    border-radius: 8px;
    background: var(--accent);
    color: var(--accent-ink);
    border: 0;
    font-weight: 600;
    cursor: pointer;
  }
  button.primary:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }
  button.ghost {
    padding: 7px 12px;
    border-radius: 8px;
    background: var(--bg-3);
    color: var(--text);
    border: 1px solid var(--border);
    cursor: pointer;
  }
  .err {
    color: var(--danger);
    font-size: 13px;
  }
  .status {
    color: var(--text-2);
    font-size: 13px;
    margin: 8px 0 14px;
  }
  .resolve-bar {
    font-size: 13px;
    padding: 8px 12px;
    border-radius: 8px;
    background: color-mix(in srgb, var(--warning) 8%, transparent);
    border: 1px solid color-mix(in srgb, var(--warning) 30%, transparent);
    color: var(--text);
    margin: 6px 0 14px;
  }
  details.page {
    border: 1px solid var(--border);
    border-radius: 10px;
    margin-bottom: 12px;
    background: var(--bg-2);
    overflow: hidden;
  }
  details.page summary {
    cursor: pointer;
    padding: 10px 14px;
    display: flex;
    align-items: center;
    gap: 12px;
    list-style: none;
  }
  details.page summary::-webkit-details-marker { display: none; }
  .page-label { font-weight: 600; }
  .page-summary { display: flex; gap: 6px; flex-wrap: wrap; }
  .chip {
    font-size: 11px;
    padding: 2px 8px;
    border-radius: 99px;
    background: var(--bg-3);
    border: 1px solid var(--border);
  }
  .chip-conflict { background: color-mix(in srgb, var(--danger) 16%, transparent); border-color: color-mix(in srgb, var(--danger) 40%, transparent); color: var(--danger); }
  .chip-mine { background: color-mix(in srgb, var(--accent) 14%, transparent); border-color: color-mix(in srgb, var(--accent) 40%, transparent); color: var(--accent-text); }
  .chip-theirs { background: color-mix(in srgb, var(--accent) 14%, transparent); border-color: color-mix(in srgb, var(--accent) 40%, transparent); color: var(--accent-text); }
  .chip-agree { background: color-mix(in srgb, var(--success) 14%, transparent); border-color: color-mix(in srgb, var(--success) 40%, transparent); color: var(--success); }
  .chip-equal { color: var(--text-2); }

  .grid-head, .grid-row {
    display: grid;
    grid-template-columns: 36px 1fr 1fr 1fr;
    gap: 0;
    border-top: 1px solid var(--border);
    font-size: 12.5px;
    font-family: ui-monospace, "SF Mono", Menlo, monospace;
  }
  .grid-head .col-h {
    padding: 6px 10px;
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-2);
    border-left: 1px solid var(--border);
  }
  .grid-row .kind-cell {
    text-align: center;
    padding: 6px 0;
    color: var(--text-2);
  }
  .grid-row .cell {
    padding: 6px 10px;
    border-left: 1px solid var(--border);
    white-space: pre-wrap;
    word-break: break-word;
  }
  .row-conflict { background: color-mix(in srgb, var(--danger) 8%, transparent); }
  .row-conflict .kind-cell { color: var(--danger); font-weight: 700; }
  .row-mineonly { background: color-mix(in srgb, var(--accent) 6%, transparent); }
  .row-theirsonly { background: color-mix(in srgb, var(--accent) 6%, transparent); }
  .row-bothagree { background: color-mix(in srgb, var(--success) 5%, transparent); }
  .row-unchanged { color: var(--text-2); }

  .resolve {
    grid-column: 2 / -1;
    display: flex;
    gap: 6px;
    padding: 0 10px 8px;
    border-left: 1px solid var(--border);
  }
  .chip-btn {
    font-size: 11px;
    padding: 3px 9px;
    border-radius: 99px;
    border: 1px solid var(--border);
    background: transparent;
    color: var(--text-2);
    cursor: pointer;
  }
  .chip-btn.active {
    background: var(--accent);
    color: var(--accent-ink);
    border-color: var(--accent);
  }

  /* v3.24.0 Task 5 — merged preview block */
  .merge-actions {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 14px 0 8px;
    flex-wrap: wrap;
  }
  .merge-stats {
    font-size: 12px;
    color: var(--text-2);
  }
  .merged-preview {
    margin: 12px 0 24px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--bg-2);
    padding: 10px 14px;
  }
  .merged-preview > summary {
    cursor: pointer;
    font-weight: 600;
    padding: 4px 0;
  }
  .merged-page {
    margin-top: 10px;
    padding-top: 8px;
    border-top: 1px dashed var(--border);
  }
  .merged-page h4 {
    margin: 0 0 6px;
    font-size: 12px;
    color: var(--text-2);
    text-transform: uppercase;
    letter-spacing: 0.6px;
  }
  .merged-lines {
    margin: 0;
    padding: 0 0 0 4px;
    list-style: none;
  }
  .merged-line {
    display: grid;
    grid-template-columns: 60px 1fr;
    gap: 10px;
    align-items: baseline;
    padding: 2px 6px;
    border-radius: 4px;
    font-size: 13px;
    line-height: 1.5;
  }
  .merged-line .src-tag {
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.5px;
    color: var(--text-2);
    text-align: right;
  }
  .merged-line.src-mine .src-tag { color: var(--accent-text); }
  .merged-line.src-theirs .src-tag { color: var(--accent-text); }
  .merged-line.src-agreed .src-tag { color: var(--success); }
  .merged-line.src-base .src-tag { color: var(--text-2); }
  .merged-line.was-conflict {
    background: color-mix(in srgb, var(--warning) 6%, transparent);
    border-left: 2px solid color-mix(in srgb, var(--warning) 55%, transparent);
  }
  .line-text {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    white-space: pre-wrap;
    word-break: break-word;
  }
  /* Round 59 — three-way first-compare skeleton. Three columns (base / mine /
     theirs) of shimmer lines in the merge shape; same shimmer family as the
     DiffPanel / Reader outline / Convert loaders. */
  .d3-skeleton {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 12px;
    margin-top: 14px;
  }
  .d3-col {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px 14px;
    border: 1px solid var(--border);
    border-radius: var(--r-md, 8px);
    background: var(--bg-2);
  }
  .d3-bar {
    height: 11px;
    border-radius: 4px;
    background: linear-gradient(
      90deg,
      color-mix(in srgb, var(--text) 7%, transparent) 0%,
      color-mix(in srgb, var(--text) 14%, transparent) 50%,
      color-mix(in srgb, var(--text) 7%, transparent) 100%
    );
    background-size: 200% 100%;
    animation: d3-shimmer 1.4s ease-in-out infinite;
  }
  .d3-col-head {
    width: 46%;
    height: 13px;
    margin-bottom: 2px;
  }
  @keyframes d3-shimmer {
    0% { background-position: 200% 0; }
    100% { background-position: -200% 0; }
  }
  @media (prefers-reduced-motion: reduce) {
    .d3-bar { animation: none; }
  }
</style>
