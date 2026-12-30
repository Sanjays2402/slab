<script lang="ts">
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import BookOpen from "@lucide/svelte/icons/book-open";
  import CircleCheck from "@lucide/svelte/icons/circle-check";
  import FolderOpen from "@lucide/svelte/icons/folder-open";
  import { basename } from "$lib/types";
  import { NEXT_TOOLS, TOOL_CARDS } from "$lib/toolbox";
  import { useFile } from "$lib/useFile";

  let { paths, noun = "PDF", message = "" }: { paths: string[]; noun?: string; message?: string } =
    $props();
  let error = $state("");
  let revealing = $state(false);

  // Carrying on with a file only makes sense for one PDF, in the main window.
  const pdf = $derived(paths.length === 1 && /\.pdf$/i.test(paths[0]) ? paths[0] : null);
  const detached =
    typeof window !== "undefined" && new URLSearchParams(window.location.search).has("windowId");
  const nextTools = TOOL_CARDS.filter((t) => NEXT_TOOLS.includes(t.id));

  async function reveal(path: string) {
    if (revealing) return;
    revealing = true;
    error = "";
    try { await revealItemInDir(path); }
    catch (e) { error = `Could not show the saved file: ${String(e)}`; }
    finally { revealing = false; }
  }

  function carryOn(e: Event) {
    const select = e.currentTarget as HTMLSelectElement;
    const tool = select.value;
    select.value = "";
    if (tool && pdf) useFile(pdf, tool);
  }
</script>

{#if paths.length > 0}
  <div class="saved-files">
    <div class="saved-heading">
      <span class="tick"><CircleCheck size={18} aria-hidden="true" /></span>
      <span class="what" role="status">{message || `${paths.length} ${noun}${paths.length === 1 ? "" : "s"} saved`}</span>
    </div>
    <div class="next">
      {#if pdf && !detached}
        <button onclick={() => useFile(pdf, "reader")}><BookOpen size={15} aria-hidden="true" /> Open in Reader</button>
      {/if}
      <button onclick={() => reveal(paths[0])} disabled={revealing}><FolderOpen size={15} aria-hidden="true" /> Show in folder</button>
      {#if pdf && !detached}
        <select aria-label="Use the saved PDF in another tool" onchange={carryOn}>
          <option value="">Use in another tool…</option>
          {#each nextTools as t (t.id)}<option value={t.id}>{t.label}</option>{/each}
        </select>
      {/if}
    </div>
    <details>
      <summary>View saved files</summary>
      <ul>
        {#each paths as path, i (`${path}-${i}`)}
          <li><button class="ghost" title={path} aria-label={`Show ${basename(path)} in folder`} onclick={() => reveal(path)} disabled={revealing}>{basename(path)}</button></li>
        {/each}
      </ul>
    </details>
    {#if error}<p class="reveal-error" role="alert">{error}</p>{/if}
  </div>
{/if}

<style>
  .saved-files { padding: 16px; border: 1px solid color-mix(in srgb, var(--success) 40%, var(--border)); border-radius: var(--r-md); background: color-mix(in srgb, var(--success) 5%, var(--bg-2)); }
  .saved-heading { display: flex; align-items: flex-start; gap: 10px; }
  .tick { display: inline-flex; margin-top: 1px; color: var(--success); }
  .what { color: var(--text); font-weight: 600; overflow-wrap: anywhere; min-width: 0; }
  .next { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 14px; }
  .next button { display: inline-flex; align-items: center; gap: 7px; }
  details { margin-top: 12px; }
  summary { cursor: pointer; color: var(--text-2); font-size: 12px; }
  ul { padding: 0; margin: 8px 0 0; list-style: none; }
  li button { text-align: left; max-width: 100%; overflow-wrap: anywhere; }
  .reveal-error { color: var(--text); border-left: 3px solid var(--danger); padding-left: 12px; overflow-wrap: anywhere; }
</style>
