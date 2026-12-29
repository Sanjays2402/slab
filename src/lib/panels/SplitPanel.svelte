<script lang="ts">
  import ToolIcon from "$lib/components/ToolIcon.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { invokeCmd } from "$lib/invoke";
  import SavedFiles from "$lib/components/SavedFiles.svelte";
  import { open } from "$lib/dialog";
  import { idle, basename, stripExt, type CmdResult, type Status } from "$lib/types";
  import { splitPlan, oddEvenSplitPlan, type OddEvenOutput, type SplitMode, type SplitRange } from "$lib/splitPlan";

  let input = $state<string | null>(null);
  let pageCount = $state<number | null>(null);
  let rangeText = $state("");
  let chunkSize = $state(1);
  let partCount = $state(2);
  let mode = $state<SplitMode | "parity" | "size">("parts");
  let maxMb = $state(10);
  let sizeWarning = $state("");
  const sizeError = $derived(Number.isFinite(maxMb) && maxMb >= 0.1 ? "" : "Enter a size of at least 0.1 MB.");
  let outDir = $state<string | null>(null);
  let status = $state<Status>(idle);
  let outputs = $state<string[]>([]);
  let loading = $state(false);
  const busy = $derived(loading || status.kind === "working");
  const plan = $derived.by((): { ranges: SplitRange[]; groups: OddEvenOutput[]; error: string } => {
    // Parts by size depend on what each page weighs, so there is nothing to preview.
    if (mode === "size") return { ranges: [], groups: [], error: "" };
    try {
      return mode === "parity"
        ? { ranges: [], groups: oddEvenSplitPlan(pageCount), error: "" }
        : { ranges: splitPlan(pageCount, mode, rangeText, chunkSize, partCount), groups: [], error: "" };
    } catch (e) {
      return { ranges: [], groups: [], error: e instanceof Error ? e.message : String(e) };
    }
  });
  const outputCount = $derived(plan.ranges.length + plan.groups.length);
  const selectedPages = $derived(plan.groups.reduce((n, g) => n + g.count, 0) + plan.ranges.reduce((n, r) => n + r.end - r.start + 1, 0));
  const stem = $derived(input ? stripExt(basename(input)) : "split");

  async function pickInput() {
    if (busy) return;
    loading = true;
    try {
      const picked = await open({ multiple: false, filters: [{ name: "PDF", extensions: ["pdf"] }] });
      if (typeof picked !== "string") return;
      input = picked;
      pageCount = null;
      outputs = [];
      status = idle;
      const res = await invoke<CmdResult<number>>("slab_page_count", { input: picked });
      if (res.kind === "ok") {
        pageCount = res.value;
        partCount = Math.min(partCount, Math.max(1, res.value));
      } else status = { kind: "err", msg: res.message };
    } catch (e) {
      status = { kind: "err", msg: String(e) };
    } finally { loading = false; }
  }

  async function pickOutDir() {
    if (busy) return;
    loading = true;
    try {
      const picked = await open({ directory: true, multiple: false });
      if (typeof picked === "string") outDir = picked;
    } catch (e) { status = { kind: "err", msg: String(e) }; }
    finally { loading = false; }
  }

  async function runSplit() {
    if (!input || busy) return;
    if (plan.error) { status = { kind: "err", msg: plan.error }; return; }
    const bySize = mode === "size";
    if (bySize && sizeError) { status = { kind: "err", msg: sizeError }; return; }
    const maxBytes = Math.round(maxMb * 1_000_000);
    const ranges = plan.ranges;
    const byParity = mode === "parity";
    const source = input;
    outputs = [];
    sizeWarning = "";
    status = { kind: "working", msg: bySize ? "Splitting by file size…" : `Splitting into ${outputCount} PDF${outputCount === 1 ? "" : "s"}…` };
    try {
      let dest = outDir;
      if (!dest) {
        const picked = await open({ directory: true, multiple: false });
        if (typeof picked !== "string") { status = idle; return; }
        dest = picked;
        outDir = dest;
      }
      if (bySize) {
        const report = await invokeCmd<{ parts: string[]; oversize_pages: number[] }>("slab_split_size", { input: source, maxBytes, outDir: dest });
        outputs = report.parts;
        const over = report.oversize_pages;
        sizeWarning = over.length
          ? `Page${over.length === 1 ? "" : "s"} ${over.join(", ")} ${over.length === 1 ? "is" : "are"} larger than the limit on ${over.length === 1 ? "its" : "their"} own; try Compress first.`
          : "";
        status = { kind: "ok", msg: `Wrote ${report.parts.length} file(s) to ${dest}` };
        return;
      }
      const res = byParity
        ? await invoke<CmdResult<string[]>>("slab_split_odd_even", { input: source, outDir: dest })
        : await invoke<CmdResult<string[]>>("slab_split_ranges", { input: source, ranges, outDir: dest });
      if (res.kind === "ok") {
        outputs = res.value;
        status = { kind: "ok", msg: `Wrote ${res.value.length} file(s) to ${dest}` };
      } else status = { kind: "err", msg: res.message };
    } catch (e) { status = { kind: "err", msg: String(e) }; }
  }
</script>

<header class="content-header">
  <h1>Split PDF</h1>
  <p class="subtitle">Split by range, every N pages, into balanced files, under a file size, or into odd and even pages.</p>
</header>

<section class="panel" aria-busy={busy}>
  {#if !input}
    <button class="dropzone" onclick={pickInput} disabled={busy}>
      <span class="dz-icon"><ToolIcon id="choose-file" size={24} /></span>
      <span class="dz-title">Choose a PDF</span>
      <span class="dz-hint">Pick a file, then describe how to slice it.</span>
    </button>
  {:else}
    <div class="file-card">
      <div class="source-info">
        <div class="file-name" title={input}>{basename(input)}</div>
        <div class="file-meta">
          {#if pageCount !== null}{pageCount} page{pageCount === 1 ? "" : "s"}{:else}…{/if}
        </div>
      </div>
      <button class="ghost" onclick={pickInput} disabled={busy}>Change</button>
    </div>

    <div class="tabs" role="group" aria-label="Split method">
      <button aria-pressed={mode === "parts"} class:tab-active={mode === "parts"} onclick={() => (mode = "parts")} disabled={busy}>
        Into N files
      </button>
      <button aria-pressed={mode === "ranges"} class:tab-active={mode === "ranges"} onclick={() => (mode = "ranges")} disabled={busy}>
        By ranges
      </button>
      <button aria-pressed={mode === "every"} class:tab-active={mode === "every"} onclick={() => (mode = "every")} disabled={busy}>
        Every N pages
      </button>
      <button aria-pressed={mode === "size"} class:tab-active={mode === "size"} onclick={() => (mode = "size")} disabled={busy}>
        By file size
      </button>
      <button aria-pressed={mode === "parity"} class:tab-active={mode === "parity"} onclick={() => (mode = "parity")} disabled={busy}>
        Odd / even
      </button>
    </div>

    {#if mode === "ranges"}
      <div class="field">
        <label class="field-label" for="split-ranges">Ranges</label>
        <input
          id="split-ranges" aria-describedby={`split-ranges-hint${plan.error ? " split-validation" : ""}`} aria-invalid={!!plan.error}
          type="text"
          placeholder="1-3, 5, 7-9"
          bind:value={rangeText}
          disabled={busy}
        />
        <span class="field-hint" id="split-ranges-hint">Comma-separated. Single pages or N-M ranges. Ranges must not overlap.</span>
      </div>
    {:else if mode === "every"}
      <div class="field">
        <label class="field-label" for="split-chunk">Pages per chunk</label>
        <input
          id="split-chunk" aria-describedby={`split-chunk-hint${plan.error ? " split-validation" : ""}`} aria-invalid={!!plan.error}
          type="number"
          min="1"
          bind:value={chunkSize}
          step="1"
          disabled={busy}
        />
        <span class="field-hint" id="split-chunk-hint">e.g. 2 → one PDF per 2-page chunk.</span>
      </div>
    {:else if mode === "parts"}
      <div class="field">
        <label class="field-label" for="split-parts">Number of output files</label>
        <input id="split-parts" aria-describedby={`split-parts-hint${plan.error ? " split-validation" : ""}`} aria-invalid={!!plan.error} type="number" min="1" max={pageCount ?? 1} step="1" bind:value={partCount} disabled={busy} />
        <span class="field-hint" id="split-parts-hint">Every page appears once. Extra pages go into the first files, so file lengths differ by at most one page.</span>
      </div>
    {:else if mode === "size"}
      <div class="field">
        <label class="field-label" for="split-size">Largest file size (MB)</label>
        <input id="split-size" aria-describedby="split-size-hint" aria-invalid={!!sizeError} type="number" min="0.1" step="any" bind:value={maxMb} disabled={busy} />
        <span class="field-hint" id="split-size-hint">{sizeError || "Each part stays under this, ready to email or upload. Pages stay in order."}</span>
      </div>
    {:else}
      <p class="field-hint">Save odd and even pages as separate PDFs for manual duplex printing or scan processing. Pages stay in their original order. Counting starts at the first page, regardless of printed page labels.</p>
    {/if}

    {#if mode !== "size"}
    <div class="split-preview">
      <h2>Output preview</h2>
      {#if loading && pageCount === null}
        <p role="status">Reading page count…</p>
      {:else if plan.error}
        <p id="split-validation" class="validation-error" role="status">{plan.error}</p>
      {:else}
        <p class="preview-summary" role="status">{outputCount} PDF{outputCount === 1 ? "" : "s"} <span>· {selectedPages} of {pageCount} pages</span></p>
        {#if selectedPages < (pageCount ?? 0)}
          <p class="field-hint">{(pageCount ?? 0) - selectedPages} unselected page{(pageCount ?? 0) - selectedPages === 1 ? "" : "s"} will be omitted.</p>
        {/if}
        <ol>
          {#each plan.groups as group}
            <li>
              <strong>{stem}-{group.parity}.pdf</strong>
              <span>{group.count === 1 ? "Page" : "Pages"} {group.preview} · {group.count} page{group.count === 1 ? "" : "s"}</span>
            </li>
          {/each}
          {#each plan.ranges.slice(0, 20) as range, i}
            <li>
              <strong>{stem}-{i + 1}-{range.start}-{range.end}.pdf</strong>
              <span>{range.start === range.end ? `Page ${range.start}` : `Pages ${range.start}–${range.end}`} · {range.end - range.start + 1} page{range.start === range.end ? "" : "s"}</span>
            </li>
          {/each}
        </ol>
        {#if plan.ranges.length > 20}<p>…and {plan.ranges.length - 20} more files.</p>{/if}
      {/if}
    </div>
    {/if}

    <div class="field">
      <label class="field-label" for="split-folder">Output folder</label>
      <div class="row">
        <input id="split-folder" title={outDir ?? ""} type="text" readonly value={outDir ?? ""} placeholder="Choose a folder…" />
        <button onclick={pickOutDir} disabled={busy}>Browse</button>
      </div>
    </div>

    <div class="actions">
      <button
        class="primary"
        onclick={runSplit}
        disabled={busy || !!plan.error || (mode === "size" && !!sizeError)}
      >
        {status.kind === "working" ? "Splitting…" : plan.error || mode === "size" ? "Split PDF" : `Create ${outputCount} PDF${outputCount === 1 ? "" : "s"}`}
      </button>
    </div>
  {/if}

  {#if status.kind === "working"}
    <div class="status" role="status">{status.msg}</div>
  {:else if status.kind === "err"}
    <div class="status err" role="alert">✕ {status.msg}</div>
  {/if}
  {#if sizeWarning && outputs.length}
    <div class="status" role="alert">{sizeWarning}</div>
  {/if}
  <SavedFiles paths={outputs} />
</section>

<style>
  .source-info { min-width: 0; }
  .file-name { overflow-wrap: anywhere; }
  .tabs { flex-wrap: wrap; }
  .field-label, .field-hint { color: var(--text-2); }
  .row input { min-width: 0; }
  input[aria-invalid="true"] { border-color: var(--danger); }
  .split-preview { padding: 16px; background: var(--bg-2); border: 1px solid var(--border); border-radius: var(--r-md); }
  .split-preview h2 { margin: 0 0 8px; font-size: 14px; }
  .preview-summary { font-weight: 600; margin: 0 0 12px; }
  .preview-summary span { color: var(--text-2); font-weight: 400; }
  .validation-error { color: var(--text); border-left: 3px solid var(--danger); padding-left: 12px; margin: 0; }
  .split-preview ol { list-style: none; padding: 0; margin: 0; max-height: 280px; overflow-y: auto; }
  .split-preview li { padding: 10px 0; display: flex; flex-direction: column; gap: 3px; border-top: 1px solid var(--border); font-size: 12px; overflow-wrap: anywhere; }
  .split-preview li span { color: var(--text-2); }
</style>
