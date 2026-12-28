<script lang="ts">
  import SavedFiles from "$lib/components/SavedFiles.svelte";
  import { invokeCmd } from "$lib/invoke";
  import { parseMergeRanges } from "$lib/mergeRanges";
  import { open, save } from "@tauri-apps/plugin-dialog";
  import { isInTauri } from "$lib/tauri";
  import { idle, basename, stripExt, type Status } from "$lib/types";

  let input = $state("");
  let pagesText = $state("");
  let status = $state<Status>(idle);
  let working = $state(false);
  let outputs = $state<string[]>([]);

  function needsDesktop(): boolean {
    if (!isInTauri()) {
      status = { kind: "err", msg: "Inverting colors needs the Slab desktop app — the browser preview can't write files." };
      return true;
    }
    return false;
  }

  async function guarded(task: () => Promise<void>) {
    if (working || needsDesktop()) return;
    working = true;
    try { await task(); }
    catch (e) { status = { kind: "err", msg: e instanceof Error ? e.message : String(e) }; }
    finally { working = false; }
  }

  /** Blank means every page, which the backend takes as an empty list. */
  function chosenPages(): number[] {
    const out = new Set<number>();
    for (const { start, end } of parseMergeRanges(pagesText)) {
      if (end - start > 100000) throw new Error("That page range is too large.");
      for (let n = start; n <= end; n++) out.add(n);
    }
    return [...out].sort((a, b) => a - b);
  }

  const pick = () => guarded(async () => {
    const picked = await open({ multiple: false, filters: [{ name: "PDF", extensions: ["pdf"] }] });
    if (typeof picked !== "string") return;
    input = picked;
    outputs = [];
    status = idle;
  });

  const run = () => guarded(async () => {
    const pages = chosenPages();
    const output = await save({
      defaultPath: `${stripExt(basename(input))}-inverted.pdf`,
      filters: [{ name: "PDF", extensions: ["pdf"] }],
    });
    if (typeof output !== "string") return;
    const norm = (p: string) => p.replace(/\\/g, "/").toLowerCase();
    if (norm(input) === norm(output)) {
      status = { kind: "err", msg: "Pick an output file that isn't the input." };
      return;
    }
    status = { kind: "working", msg: "Inverting colors…" };
    outputs = [];
    await invokeCmd<number>("slab_invert_colors", { input, output, opts: { pages } });
    outputs = [output];
    status = idle;
  });
</script>

<header class="content-header">
  <h1>Invert colors</h1>
  <p class="subtitle">Make a dark-mode copy for night reading: white paper turns black, black text turns white.</p>
</header>

<section class="panel" aria-busy={working}>
  <div class="file-card">
    <div class="slot">
      <div class="file-name">PDF to invert</div>
      <div class="file-meta" title={input}>{input ? basename(input) : "No file chosen"}</div>
    </div>
    <button onclick={pick} disabled={working}>{input ? "Change" : "Choose PDF"}</button>
  </div>

  <label class="field">
    <span class="field-label">Pages</span>
    <input type="text" bind:value={pagesText} placeholder="All pages — or e.g. 1-3, 5" disabled={working} />
  </label>

  <p class="field-hint">Photos are inverted too. Highlights, links and form fields keep their own colors. Text stays selectable.</p>

  <div class="actions">
    <button class="primary" onclick={run} disabled={working || !input}>
      {status.kind === "working" ? "Inverting…" : "Invert colors"}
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
  .field-hint { color: var(--text-2); }
</style>
