<script lang="ts">
  import SavedFiles from "$lib/components/SavedFiles.svelte";
  import { invokeCmd } from "$lib/invoke";
  import { open, save } from "@tauri-apps/plugin-dialog";
  import { isInTauri } from "$lib/tauri";
  import { idle, basename, stripExt, type Status } from "$lib/types";

  let input = $state("");
  let paper = $state<"a4" | "letter" | "legal" | "a3" | "a5">("a4");
  let orientation = $state<"auto" | "portrait" | "landscape">("auto");
  let marginMm = $state(0);
  let status = $state<Status>(idle);
  let choosing = $state(false);
  let outputs = $state<string[]>([]);
  const busy = $derived(choosing || status.kind === "working");
  // A5 is the narrowest sheet at 148 mm, so 50 mm a side always leaves room.
  const marginError = $derived(
    Number.isFinite(marginMm) && marginMm >= 0 && marginMm <= 50 ? "" : "Enter a margin from 0 to 50 mm."
  );

  function needsDesktop(): boolean {
    if (!isInTauri()) {
      status = { kind: "err", msg: "Resizing needs the Slab desktop app — the browser preview can't write files." };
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
      status = idle;
    } catch (e) { status = { kind: "err", msg: String(e) }; }
    finally { choosing = false; }
  }

  async function run() {
    if (busy || !input || marginError || needsDesktop()) return;
    choosing = true;
    try {
      const output = await save({
        defaultPath: `${stripExt(basename(input))}-${paper}.pdf`,
        filters: [{ name: "PDF", extensions: ["pdf"] }],
      });
      if (typeof output !== "string") return;
      const norm = (p: string) => p.replace(/\\/g, "/").toLowerCase();
      if (norm(input) === norm(output)) {
        status = { kind: "err", msg: "Pick an output file that isn't the input." };
        return;
      }
      status = { kind: "working", msg: "Resizing…" };
      outputs = [];
      const opts = { paper, orientation, margin: (marginMm * 72) / 25.4 };
      const pages = await invokeCmd<number>("slab_resize_pages", { input, output, opts });
      outputs = [output];
      status = { kind: "ok", msg: `Resized ${pages} page(s) → ${output}` };
    } catch (e) {
      status = { kind: "err", msg: String(e) };
    } finally { choosing = false; }
  }
</script>

<header class="content-header">
  <h1>Resize pages</h1>
  <p class="subtitle">Put every page on one paper size. Pages are scaled to fit and centred — nothing is cut off or stretched.</p>
</header>

<section class="panel" aria-busy={busy}>
  <div class="file-card">
    <div class="slot">
      <div class="file-name">PDF to resize</div>
      <div class="file-meta" title={input}>{input ? basename(input) : "No file chosen"}</div>
    </div>
    <button onclick={pick} disabled={busy}>{input ? "Change" : "Choose PDF"}</button>
  </div>

  <div class="field">
    <label class="field-label" for="resize-paper">Paper size</label>
    <select id="resize-paper" bind:value={paper} disabled={busy}>
      <option value="a4">A4 (210 × 297 mm)</option>
      <option value="letter">US Letter (8.5 × 11 in)</option>
      <option value="legal">US Legal (8.5 × 14 in)</option>
      <option value="a3">A3 (297 × 420 mm)</option>
      <option value="a5">A5 (148 × 210 mm)</option>
    </select>
  </div>

  <div class="field">
    <label class="field-label" for="resize-orientation">Orientation</label>
    <select id="resize-orientation" bind:value={orientation} disabled={busy}>
      <option value="auto">Match each page</option>
      <option value="portrait">Portrait</option>
      <option value="landscape">Landscape</option>
    </select>
  </div>

  <div class="field">
    <label class="field-label" for="resize-margin">Margin (mm)</label>
    <input id="resize-margin" type="number" min="0" max="50" step="any" bind:value={marginMm} aria-invalid={!!marginError} aria-describedby="resize-margin-hint" disabled={busy} />
    <span class="field-hint" id="resize-margin-hint">{marginError || "Blank space kept on every side."}</span>
  </div>

  <div class="actions">
    <button class="primary" onclick={run} disabled={busy || !input || !!marginError}>
      {status.kind === "working" ? "Resizing…" : "Resize pages"}
    </button>
  </div>

  {#if status.kind === "working"}
    <div class="status" role="status">{status.msg}</div>
  {:else if status.kind === "err"}
    <div class="status err" role="alert">✕ {status.msg}</div>
  {/if}
  <SavedFiles paths={outputs} />
</section>

<style>
  .slot { min-width: 0; }
  .file-meta { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .field-label, .field-hint { color: var(--text-2); }
</style>
