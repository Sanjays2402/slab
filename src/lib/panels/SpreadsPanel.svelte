<script lang="ts">
  import FilePick from "$lib/components/FilePick.svelte";
  import ResultCard from "$lib/components/ResultCard.svelte";
  import { invokeCmd } from "$lib/invoke";
  import { chooseOutput, open } from "$lib/dialog";
  import { isInTauri } from "$lib/tauri";
  import { idle, type Status } from "$lib/types";

  let input = $state("");
  let keepFirst = $state(false);
  let rightFirst = $state(false);
  let allPages = $state(false);
  let status = $state<Status>(idle);
  let choosing = $state(false);
  const busy = $derived(choosing || status.kind === "working");

  function needsDesktop(): boolean {
    if (isInTauri()) return false;
    status = { kind: "err", msg: "Splitting spreads needs the Slab desktop app — the browser preview can't write files." };
    return true;
  }

  async function guarded(task: () => Promise<void>) {
    if (busy || needsDesktop()) return;
    choosing = true;
    try { await task(); }
    catch (e) { status = { kind: "err", msg: e instanceof Error ? e.message : String(e) }; }
    finally { choosing = false; }
  }

  const pick = () => guarded(async () => {
    const picked = await open({ multiple: false, filters: [{ name: "PDF", extensions: ["pdf"] }] });
    if (typeof picked !== "string") return;
    input = picked;
    status = idle;
  });

  const run = () => guarded(async () => {
    const output = await chooseOutput(input, "pages");
    if (!output) return;
    status = { kind: "working", msg: "Splitting…" };
    const r = await invokeCmd<{ pages_in: number; pages_out: number; split: number }>("slab_split_spreads", {
      input,
      output,
      opts: { keep_first: keepFirst, right_first: rightFirst, all_pages: allPages },
    });
    status = {
      kind: "ok",
      msg: `Split ${r.split} spread${r.split === 1 ? "" : "s"}: ${r.pages_in} page${r.pages_in === 1 ? "" : "s"} became ${r.pages_out}.`,
      saved: [output],
    };
  });
</script>

<header class="content-header">
  <h1>Split spreads</h1>
  <p class="subtitle">Scanned an open book? Cut each wide page down the middle, so every page is on its own.</p>
</header>

<section class="panel" aria-busy={busy}>
  <FilePick label="Scan with double pages" path={input} onpick={pick} disabled={busy} />

  <div class="choices">
    <label><input type="checkbox" bind:checked={keepFirst} disabled={busy} /> Keep page 1 whole, as a cover</label>
    <label><input type="checkbox" bind:checked={rightFirst} disabled={busy} /> The book reads right to left</label>
    <label><input type="checkbox" bind:checked={allPages} disabled={busy} /> Split tall pages too, not only wide ones</label>
  </div>
  <p class="field-hint">Each half keeps its links, notes and searchable text. The hidden half stays in the file, so use Redact for anything private.</p>

  <div class="actions">
    <button class="primary" onclick={run} disabled={busy || !input}>Split spreads</button>
  </div>

  {#if status.kind === "working"}
    <div class="status" role="status">{status.msg}</div>
  {:else if status.kind === "ok"}
    <ResultCard msg={status.msg} saved={status.saved} />
  {:else if status.kind === "err"}
    <div class="status err" role="alert">✕ {status.msg}</div>
  {/if}
</section>

<style>
  .choices { display: grid; gap: 10px; }
  .choices label { display: flex; align-items: center; gap: 9px; color: var(--text); }
  .field-hint { margin: 0; }
</style>
