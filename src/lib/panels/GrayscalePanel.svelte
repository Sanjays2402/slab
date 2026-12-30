<script lang="ts">
  import FilePick from "$lib/components/FilePick.svelte";
  import ResultCard from "$lib/components/ResultCard.svelte";
  import { invokeCmd } from '$lib/invoke';
  import { chooseOutput, open as openDialog } from '$lib/dialog';
  import { isInTauri } from '$lib/tauri';

  let inputPath = $state('');
  let saved = $state<string[]>([]);
  let pagesText = $state('');
  let busy = $state(false);
  let result = $state('');
  let error = $state('');

  async function pickInput() {
    if (!isInTauri()) {
      error = 'This tool needs the Slab desktop app.';
      return;
    }
    const sel = await openDialog({ filters: [{ name: 'PDF', extensions: ['pdf'] }] });
    if (typeof sel !== 'string') return;
    inputPath = sel;
    saved = [];
    error = '';
  }

  function parsePages(s: string): number[] {
    // "1-3, 7" → [1,2,3,7]. A bare "" means all pages (Rust treats an
    // empty list as "every page"), so a dropped range must never
    // silently become [] — that would convert the whole document.
    const out: number[] = [];
    for (const part of s.split(",")) {
      const p = part.trim();
      if (!p) continue;
      if (p.includes("-")) {
        const [a, b] = p.split("-").map((x) => parseInt(x.trim(), 10));
        if (Number.isFinite(a) && Number.isFinite(b)) {
          for (let i = Math.max(1, Math.min(a, b)); i <= Math.max(a, b); i++) out.push(i);
        }
      } else {
        const n = parseInt(p, 10);
        if (Number.isFinite(n) && n >= 1) out.push(n);
      }
    }
    return out;
  }

  async function run() {
    error = '';
    result = '';
    if (!isInTauri()) {
      error = 'This tool needs the Slab desktop app.';
      return;
    }
    try {
      const output = await chooseOutput(inputPath, 'gray');
      if (!output) return;
      busy = true;
      saved = [];
      const pages = parsePages(pagesText);
      const n = await invokeCmd<number>('slab_grayscale', {
        input: inputPath,
        output,
        opts: { pages }
      });
      result = n > 0 ? 'Turned the text and shapes gray.' : 'Nothing to change: the text and shapes have no colors.';
      saved = [output];
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }
</script>

<div class="panel">
  <header>
    <h1 class="tool-title">Color → Grayscale</h1>
    <p class="subtitle">
      Turn colored text, lines and shapes gray. They stay sharp, and text stays selectable.
    </p>
  </header>

  <FilePick path={inputPath} onpick={pickInput} disabled={busy} />


  <div class="row">
    <label for="gs-pages">Pages</label>
    <input id="gs-pages" type="text" bind:value={pagesText} placeholder="All pages — or e.g. 1-3, 5" />
  </div>

  <div class="actions">
    <button class="primary" onclick={run} disabled={busy || !inputPath}>
      {busy ? 'Converting…' : 'Convert to Grayscale'}
    </button>
  </div>

  {#if result}
    <ResultCard msg={result} saved={saved} />
  {/if}
  {#if error}
    <div class="result err">⚠ {error}</div>
  {/if}

  <div class="note">
    <strong>Pictures keep their colors.</strong> Only text, lines and shapes are changed.
  </div>
</div>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }
  .row { display: flex; flex-direction: column; gap: 0.375rem; }
  label { color: var(--muted); font-size: 0.8125rem; font-weight: 500; }
  input[type="text"] {
    padding: 0.5rem 0.75rem;
    background: var(--bg-2);
    border: 1px solid var(--border);
    border-radius: 6px;
    color: var(--text);
    font-family: inherit;
    font-size: 0.875rem;
  }
  button {
    padding: 0.5rem 1rem;
    background: var(--bg-2);
    border: 1px solid var(--border);
    border-radius: 6px;
    color: var(--text);
    cursor: pointer;
    font-size: 0.875rem;
    transition: background 0.1s;
  }
  button:hover { background: var(--bg-3); }
  button:disabled { opacity: 0.5; cursor: not-allowed; }
  button.primary {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--accent-ink);
    font-weight: 500;
  }
  button.primary:hover { background: var(--accent-2); }
  .actions { display: flex; gap: 0.5rem; margin-top: 0.5rem; }
  .result { padding: 0.75rem 1rem; border-radius: 6px; font-size: 0.875rem; }
  .err {
    background: color-mix(in srgb, var(--danger) 10%, transparent);
    color: var(--danger);
    border: 1px solid color-mix(in srgb, var(--danger) 30%, transparent);
  }
  .note {
    padding: 0.75rem 1rem;
    background: color-mix(in srgb, var(--warning) 8%, transparent);
    border-left: 2px solid color-mix(in srgb, var(--warning) 50%, transparent);
    border-radius: 4px;
    color: var(--muted);
    font-size: 0.8125rem;
    line-height: 1.5;
  }
</style>
