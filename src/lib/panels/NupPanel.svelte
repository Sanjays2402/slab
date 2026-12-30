<script lang="ts">
  import FilePick from "$lib/components/FilePick.svelte";
  import ResultCard from "$lib/components/ResultCard.svelte";
  import { invokeCmd } from '$lib/invoke';
  import { chooseOutput, open as openDialog } from '$lib/dialog';
  import { isInTauri } from '$lib/tauri';

  let inputPath = $state('');
  let saved = $state<string[]>([]);
  let n = $state(4);
  let gap = $state(6);
  let margin = $state(12);
  let busy = $state(false);
  let result = $state('');
  let error = $state('');

  const nOptions = [2, 4, 6, 9];

  // Grid layout for preview
  const layouts: Record<number, { cols: number; rows: number }> = {
    2: { cols: 2, rows: 1 },
    4: { cols: 2, rows: 2 },
    6: { cols: 3, rows: 2 },
    9: { cols: 3, rows: 3 }
  };

  let layout = $derived(layouts[n]);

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

  async function run() {
    error = '';
    result = '';
    if (!isInTauri()) {
      error = 'This tool needs the Slab desktop app.';
      return;
    }
    try {
      const output = await chooseOutput(inputPath, 'n-up');
      if (!output) return;
      busy = true;
      saved = [];
      const sheets = await invokeCmd<number>('slab_nup', {
        input: inputPath,
        output,
        opts: { n, gap, margin }
      });
      result = `Made ${sheets} sheet${sheets === 1 ? '' : 's'}.`;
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
    <h1 class="tool-title">N-up</h1>
    <p class="subtitle">Combine multiple pages onto a single sheet — great for printing handouts or saving paper.</p>
  </header>

  <FilePick path={inputPath} onpick={pickInput} disabled={busy} />


  <div class="row">
    <label for="nup-l3">Pages per sheet</label>
    <div class="seg">
      {#each nOptions as opt (opt)}
        <button id="nup-l3"
          class="seg-btn"
          class:active={n === opt}
          onclick={() => (n = opt)}
        >
          {opt}-up
        </button>
      {/each}
    </div>
  </div>

  <div class="grid-2">
    <div class="row">
      <label for="nup-gap">Gap (pt)</label>
      <input id="nup-gap" type="number" min="0" max="60" step="1" bind:value={gap} />
    </div>
    <div class="row">
      <label for="nup-margin">Margin (pt)</label>
      <input id="nup-margin" type="number" min="0" max="60" step="1" bind:value={margin} />
    </div>
  </div>

  <div class="row">
    <label>Preview</label>
    <div class="preview">
      <div
        class="sheet"
        style="grid-template-columns: repeat({layout.cols}, 1fr); grid-template-rows: repeat({layout.rows}, 1fr); padding: {margin / 4}px; gap: {gap / 4}px;"
      >
        {#each Array(n) as _, i (i)}
          <div class="cell">{i + 1}</div>
        {/each}
      </div>
      <span class="preview-label">{layout.cols} × {layout.rows} grid</span>
    </div>
  </div>

  <div class="actions">
    <button class="primary" onclick={run} disabled={busy || !inputPath}>
      {busy ? 'Composing…' : `Make ${n}-up PDF`}
    </button>
  </div>

  {#if result}
    <ResultCard msg={result} saved={saved} />
  {/if}
  {#if error}
    <div class="result err">⚠ {error}</div>
  {/if}
</div>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }
  .row {
    display: flex;
    flex-direction: column;
    gap: 0.375rem;
  }
  .grid-2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 1rem;
  }
  label {
    color: var(--muted);
    font-size: 0.8125rem;
    font-weight: 500;
  }
  input[type="number"] {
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
  button:hover {
    background: var(--bg-3);
  }
  button:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  button.primary {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--accent-ink);
    font-weight: 500;
  }
  button.primary:hover {
    background: var(--accent-2);
  }
  .seg {
    display: flex;
    gap: 0.25rem;
    background: var(--bg-2);
    padding: 0.25rem;
    border-radius: 6px;
    border: 1px solid var(--border);
    width: fit-content;
  }
  .seg-btn {
    padding: 0.375rem 1rem;
    background: transparent;
    border: none;
    color: var(--muted);
    cursor: pointer;
  }
  .seg-btn.active {
    background: var(--accent);
    color: var(--accent-ink);
  }
  .preview {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.5rem;
  }
  .sheet {
    width: 180px;
    height: 240px;
    background: #fff;
    border: 1px solid var(--border);
    border-radius: 4px;
    display: grid;
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.2);
  }
  .cell {
    background: #f1f5f9;
    border: 1px dashed #cbd5e1;
    border-radius: 2px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: #64748b;
    font-size: 0.75rem;
    font-weight: 600;
  }
  .preview-label {
    color: var(--muted);
    font-size: 0.75rem;
  }
  .actions {
    display: flex;
    gap: 0.5rem;
    margin-top: 0.5rem;
  }
  .result {
    padding: 0.75rem 1rem;
    border-radius: 6px;
    font-size: 0.875rem;
  }
  .err {
    background: rgba(239, 68, 68, 0.1);
    color: rgb(248, 113, 113);
    border: 1px solid rgba(239, 68, 68, 0.3);
  }
</style>
