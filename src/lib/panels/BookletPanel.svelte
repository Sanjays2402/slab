<script lang="ts">
  import SavedFiles from "$lib/components/SavedFiles.svelte";
  import { invokeCmd } from "$lib/invoke";
  import { open, save } from "@tauri-apps/plugin-dialog";
  import { isInTauri } from "$lib/tauri";
  import { idle, basename, stripExt, type Status } from "$lib/types";

  type Report = { source_pages: number; signature_pages: number; sheets: number; output_pages: number };

  let input = $state("");
  let status = $state<Status>(idle);
  let report = $state<Report | null>(null);
  let choosing = $state(false);
  let outputs = $state<string[]>([]);
  const busy = $derived(choosing || status.kind === "working");
  const blanks = $derived(report ? report.signature_pages - report.source_pages : 0);

  function needsDesktop(): boolean {
    if (!isInTauri()) {
      status = { kind: "err", msg: "Making a booklet needs the Slab desktop app — the browser preview can't write files." };
      return true;
    }
    return false;
  }

  async function pick() {
    if (busy || needsDesktop()) return;
    choosing = true;
    try {
      const picked = await open({ multiple: false, filters: [{ name: "PDF", extensions: ["pdf"] }] });
      if (typeof picked !== "string") return;
      input = picked;
      outputs = [];
      report = null;
      status = idle;
    } catch (e) { status = { kind: "err", msg: String(e) }; }
    finally { choosing = false; }
  }

  async function run() {
    if (busy || !input || needsDesktop()) return;
    choosing = true;
    try {
      const output = await save({
        defaultPath: `${stripExt(basename(input))}-booklet.pdf`,
        filters: [{ name: "PDF", extensions: ["pdf"] }],
      });
      if (typeof output !== "string") return;
      const norm = (p: string) => p.replace(/\\/g, "/").toLowerCase();
      if (norm(input) === norm(output)) {
        status = { kind: "err", msg: "Pick an output file that isn't the input." };
        return;
      }
      status = { kind: "working", msg: "Arranging pages…" };
      outputs = [];
      report = null;
      report = await invokeCmd<Report>("slab_booklet", { input, output, opts: { margin: 18, gap: 12 } });
      outputs = [output];
      status = { kind: "ok", msg: `Saved → ${output}` };
    } catch (e) {
      status = { kind: "err", msg: String(e) };
    } finally { choosing = false; }
  }
</script>

<header class="content-header">
  <h1>Booklet</h1>
  <p class="subtitle">Arrange pages two to a sheet side so that the printed stack folds into a booklet in reading order.</p>
</header>

<section class="panel" aria-busy={busy}>
  <div class="file-card">
    <div class="slot">
      <div class="file-name">PDF to print as a booklet</div>
      <div class="file-meta" title={input}>{input ? basename(input) : "No file chosen"}</div>
    </div>
    <button onclick={pick} disabled={busy}>{input ? "Change" : "Choose PDF"}</button>
  </div>

  <p class="field-hint">Print double-sided with <strong>flip on short edge</strong>, stack the sheets in order, fold them down the middle and staple.</p>

  <div class="actions">
    <button class="primary" onclick={run} disabled={busy || !input}>
      {status.kind === "working" ? "Arranging…" : "Make booklet"}
    </button>
  </div>

  {#if status.kind === "working"}
    <div class="status" role="status">{status.msg}</div>
  {:else if status.kind === "err"}
    <div class="status err" role="alert">✕ {status.msg}</div>
  {/if}
  {#if report}
    <p class="field-hint" role="status">{report.sheets} sheet{report.sheets === 1 ? "" : "s"} of paper{blanks ? `, with ${blanks} blank page${blanks === 1 ? "" : "s"} at the end` : ""}.</p>
  {/if}
  <SavedFiles paths={outputs} />
</section>

<style>
  .slot { min-width: 0; }
  .file-meta { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .field-hint { color: var(--text-2); }
</style>
