<script lang="ts">
  import SavedFiles from "$lib/components/SavedFiles.svelte";
  import { invokeCmd } from "$lib/invoke";
  import { open } from "@tauri-apps/plugin-dialog";
  import { isInTauri } from "$lib/tauri";
  import { idle, basename, stripExt, type Status } from "$lib/types";

  type Report = { files: string[]; skipped: string[] };

  let input = $state("");
  let status = $state<Status>(idle);
  let report = $state<Report | null>(null);
  let working = $state(false);

  function needsDesktop(): boolean {
    if (!isInTauri()) {
      status = { kind: "err", msg: "Extracting images needs the Slab desktop app — the browser preview can't write files." };
      return true;
    }
    return false;
  }

  async function guarded(task: () => Promise<void>) {
    if (working || needsDesktop()) return;
    working = true;
    try { await task(); }
    catch (e) { status = { kind: "err", msg: String(e) }; }
    finally { working = false; }
  }

  const pick = () => guarded(async () => {
    const picked = await open({ multiple: false, filters: [{ name: "PDF", extensions: ["pdf"] }] });
    if (typeof picked !== "string") return;
    input = picked;
    report = null;
    status = idle;
  });

  const run = () => guarded(async () => {
    const parent = await open({ directory: true, multiple: false, title: "Save images to" });
    if (typeof parent !== "string") return;
    const sep = parent.includes("\\") ? "\\" : "/";
    const outDir = `${parent.replace(/[\\/]+$/, "")}${sep}${stripExt(basename(input))}-images`;
    status = { kind: "working", msg: "Extracting images…" };
    report = null;
    report = await invokeCmd<Report>("slab_extract_images", { input, outDir });
    status = idle;
  });
</script>

<header class="content-header">
  <h1>Extract images</h1>
  <p class="subtitle">Save the pictures inside a PDF as separate files, at their original resolution.</p>
</header>

<section class="panel" aria-busy={working}>
  <div class="file-card">
    <div class="slot">
      <div class="file-name">PDF with images</div>
      <div class="file-meta" title={input}>{input ? basename(input) : "No file chosen"}</div>
    </div>
    <button onclick={pick} disabled={working}>{input ? "Change" : "Choose PDF"}</button>
  </div>

  <p class="field-hint">JPEG photos are copied exactly as stored. Other pictures are saved as PNG, and black-and-white scans as TIFF. To turn whole pages into pictures, use <strong>PDF → Images</strong>.</p>

  <div class="actions">
    <button class="primary" onclick={run} disabled={working || !input}>
      {status.kind === "working" ? "Extracting…" : "Save images"}
    </button>
  </div>

  {#if status.kind === "working"}
    <div class="status" role="status">{status.msg}</div>
  {:else if status.kind === "err"}
    <div class="status err" role="alert">✕ {status.msg}</div>
  {/if}
  {#if report}
    {#if report.files.length === 0 && report.skipped.length === 0}
      <p class="field-hint" role="status">No images found in this PDF. Drawings made of lines and text aren't images.</p>
    {/if}
    {#if report.skipped.length > 0}
      <div class="status err" role="alert">
        {report.skipped.length} image{report.skipped.length === 1 ? "" : "s"} couldn't be saved:
        <ul>
          {#each report.skipped as line (line)}<li>{line}</li>{/each}
        </ul>
      </div>
    {/if}
  {/if}
  <SavedFiles paths={report?.files ?? []} noun="image" />
</section>

<style>
  .slot { min-width: 0; }
  .file-meta { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .field-hint { color: var(--text-2); }
</style>
