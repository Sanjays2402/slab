<script lang="ts">
  import SavedFiles from "$lib/components/SavedFiles.svelte";
  import { invokeCmd } from "$lib/invoke";
  import { open, save } from "@tauri-apps/plugin-dialog";
  import { isInTauri } from "$lib/tauri";
  import { idle, basename, stripExt, formatBytes, type Status } from "$lib/types";

  type Attachment = { name: string; size: number | null; page: number | null };

  let input = $state("");
  let items = $state<Attachment[]>([]);
  let selected = $state<string[]>([]);
  let loaded = $state(false);
  let status = $state<Status>(idle);
  let working = $state(false);
  let outputs = $state<string[]>([]);
  let noun = $state("PDF");

  function needsDesktop(): boolean {
    if (!isInTauri()) {
      status = { kind: "err", msg: "Attachments need the Slab desktop app — the browser preview can't read or write files." };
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

  async function load(path: string) {
    input = path;
    items = [];
    selected = [];
    loaded = false;
    items = await invokeCmd<Attachment[]>("slab_attachments_list", { input: path });
    loaded = true;
  }

  const pick = () => guarded(async () => {
    const picked = await open({ multiple: false, filters: [{ name: "PDF", extensions: ["pdf"] }] });
    if (typeof picked !== "string") return;
    outputs = [];
    status = idle;
    await load(picked);
  });

  async function chooseOutput(suffix: string): Promise<string | null> {
    const output = await save({
      defaultPath: `${stripExt(basename(input))}-${suffix}.pdf`,
      filters: [{ name: "PDF", extensions: ["pdf"] }],
    });
    if (typeof output !== "string") return null;
    const norm = (p: string) => p.replace(/\\/g, "/").toLowerCase();
    if (norm(input) === norm(output)) {
      status = { kind: "err", msg: "Pick an output file that isn't the input." };
      return null;
    }
    return output;
  }

  // After writing a new PDF, carry on with that file so the list stays true.
  async function finish(output: string) {
    await load(output);
    outputs = [output];
    noun = "PDF";
    status = idle;
  }

  const add = () => guarded(async () => {
    const picked = await open({ multiple: true, title: "Files to attach" });
    const files = Array.isArray(picked) ? picked : picked ? [picked] : [];
    if (files.length === 0) return;
    const output = await chooseOutput("attached");
    if (!output) return;
    status = { kind: "working", msg: "Attaching…" };
    outputs = [];
    await invokeCmd<number>("slab_attachments_add", { input, files, output });
    await finish(output);
  });

  const saveOut = () => guarded(async () => {
    const outDir = await open({ directory: true, multiple: false, title: "Save attachments to" });
    if (typeof outDir !== "string") return;
    status = { kind: "working", msg: "Saving…" };
    outputs = [];
    outputs = await invokeCmd<string[]>("slab_attachments_save", { input, names: [...selected], outDir });
    noun = "file";
    status = idle;
  });

  const remove = () => guarded(async () => {
    if (selected.length === 0) return;
    const output = await chooseOutput("removed");
    if (!output) return;
    status = { kind: "working", msg: "Removing…" };
    outputs = [];
    await invokeCmd<number>("slab_attachments_remove", { input, names: [...selected], output });
    await finish(output);
  });
</script>

<header class="content-header">
  <h1>Attachments</h1>
  <p class="subtitle">See the files carried inside a PDF, save them, add more, or take them out before sharing.</p>
</header>

<section class="panel" aria-busy={working}>
  <div class="file-card">
    <div class="slot">
      <div class="file-name">PDF</div>
      <div class="file-meta" title={input}>{input ? basename(input) : "No file chosen"}</div>
    </div>
    <button onclick={pick} disabled={working}>{input ? "Change" : "Choose PDF"}</button>
  </div>

  {#if loaded}
    {#if items.length === 0}
      <p class="field-hint" role="status">This PDF has no attachments.</p>
    {:else}
      <ul class="attachments" aria-label="Attached files">
        {#each items as item (item.name)}
          <li>
            <label>
              <input type="checkbox" bind:group={selected} value={item.name} disabled={working} />
              <span class="name">{item.name}</span>
              <span class="meta">
                {item.size === null ? "unreadable" : formatBytes(item.size)}{item.page ? ` · page ${item.page}` : ""}
              </span>
            </label>
          </li>
        {/each}
      </ul>
      <p class="field-hint">Attachments can be any kind of file. Only open ones from people you trust.</p>
    {/if}
  {/if}

  <div class="actions">
    <button onclick={add} disabled={working || !loaded}>Add files…</button>
    <button onclick={remove} disabled={working || selected.length === 0}>Remove selected</button>
    <button class="primary" onclick={saveOut} disabled={working || items.length === 0}>
      {selected.length ? `Save ${selected.length} selected` : "Save all"}
    </button>
  </div>

  {#if status.kind === "working"}
    <div class="status" role="status">{status.msg}</div>
  {:else if status.kind === "err"}
    <div class="status err" role="alert">✕ {status.msg}</div>
  {/if}
  <SavedFiles paths={outputs} {noun} />
</section>

<style>
  .slot { min-width: 0; }
  .file-meta { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .field-hint { color: var(--text-2); }
  .attachments { list-style: none; padding: 0; margin: 0; display: grid; gap: 6px; }
  .attachments label { display: flex; align-items: center; gap: 10px; padding: 10px 12px; border: 1px solid var(--border); border-radius: var(--r-md); }
  .name { flex: 1; min-width: 0; overflow-wrap: anywhere; color: var(--text); }
  .meta { color: var(--text-2); font-size: 12px; white-space: nowrap; }
</style>
