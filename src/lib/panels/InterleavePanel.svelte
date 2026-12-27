<script lang="ts">
  import SavedFiles from "$lib/components/SavedFiles.svelte";
  import { invokeCmd } from "$lib/invoke";
  import { open, save } from "@tauri-apps/plugin-dialog";
  import { isInTauri } from "$lib/tauri";
  import { idle, basename, type Status } from "$lib/types";

  let front = $state("");
  let back = $state("");
  // A flipped stack comes out of the scanner last sheet first.
  let reverseBack = $state(true);
  let status = $state<Status>(idle);
  let choosing = $state(false);
  let outputs = $state<string[]>([]);
  const busy = $derived(choosing || status.kind === "working");

  function needsDesktop(): boolean {
    if (!isInTauri()) {
      status = { kind: "err", msg: "Interleaving needs the Slab desktop app — the browser preview can't write files." };
      return true;
    }
    return false;
  }

  async function pick(side: "front" | "back") {
    if (busy || needsDesktop()) return;
    choosing = true;
    try {
      const picked = await open({ multiple: false, filters: [{ name: "PDF", extensions: ["pdf"] }] });
      if (typeof picked !== "string") return;
      if (side === "front") front = picked;
      else back = picked;
      outputs = [];
      status = idle;
    } catch (e) { status = { kind: "err", msg: String(e) }; }
    finally { choosing = false; }
  }

  async function run() {
    if (busy || !front || !back || needsDesktop()) return;
    choosing = true;
    try {
      const output = await save({
        defaultPath: "interleaved.pdf",
        filters: [{ name: "PDF", extensions: ["pdf"] }],
      });
      if (typeof output !== "string") return;
      const norm = (p: string) => p.replace(/\\/g, "/").toLowerCase();
      if ([front, back].some((p) => norm(p) === norm(output))) {
        status = { kind: "err", msg: "Pick an output file that isn't one of the inputs." };
        return;
      }
      status = { kind: "working", msg: "Interleaving…" };
      outputs = [];
      const saved = await invokeCmd<string>("slab_interleave", { front, back, output, reverseBack });
      outputs = [saved];
      status = { kind: "ok", msg: `Saved → ${saved}` };
    } catch (e) {
      status = { kind: "err", msg: String(e) };
    } finally { choosing = false; }
  }
</script>

<header class="content-header">
  <h1>Interleave scans</h1>
  <p class="subtitle">Scanned a double-sided stack on a one-sided scanner? Put the fronts and backs back in reading order.</p>
</header>

<section class="panel" aria-busy={busy}>
  {#each [{ side: "front", label: "Front sides", path: front }, { side: "back", label: "Back sides", path: back }] as const as slot (slot.side)}
    <div class="file-card">
      <div class="slot">
        <div class="file-name">{slot.label}</div>
        <div class="file-meta" title={slot.path}>{slot.path ? basename(slot.path) : "No file chosen"}</div>
      </div>
      <button onclick={() => pick(slot.side)} disabled={busy} aria-label={`Choose the ${slot.label.toLowerCase()} PDF`}>
        {slot.path ? "Change" : "Choose PDF"}
      </button>
    </div>
  {/each}

  <label class="check">
    <input type="checkbox" bind:checked={reverseBack} disabled={busy} />
    <span>Back sides were scanned last page first (I flipped the whole stack)</span>
  </label>

  <div class="actions">
    <button class="primary" onclick={run} disabled={busy || !front || !back}>
      {status.kind === "working" ? "Interleaving…" : "Interleave"}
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
  .check { display: flex; align-items: center; gap: 8px; font-size: 13px; color: var(--text-2); }
</style>
