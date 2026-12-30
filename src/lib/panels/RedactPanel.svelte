<script lang="ts">
  import FilePick from "$lib/components/FilePick.svelte";
  import ResultCard from "$lib/components/ResultCard.svelte";
  import { invokeCmd } from '$lib/invoke';
  import { chooseOutput, open as openDialog } from '$lib/dialog';
  import { isInTauri } from '$lib/tauri';

  type Rect = { page: number; x: number; y: number; w: number; h: number };

  let inputPath = $state('');
  let saved = $state<string[]>([]);
  let rects: Rect[] = $state([{ page: 1, x: 10, y: 10, w: 30, h: 5 }]);
  let busy = $state(false);
  let result = $state('');
  let error = $state('');

  function addRect() {
    const last = rects[rects.length - 1];
    rects = [...rects, last ? { ...last, page: last.page } : { page: 1, x: 10, y: 10, w: 30, h: 5 }];
  }

  function removeRect(i: number) {
    rects = rects.filter((_, idx) => idx !== i);
    if (rects.length === 0) rects = [{ page: 1, x: 10, y: 10, w: 30, h: 5 }];
  }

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
    if (rects.length === 0) {
      error = 'Add at least one redaction rectangle';
      return;
    }
    try {
      const output = await chooseOutput(inputPath, 'redacted');
      if (!output) return;
      busy = true;
      saved = [];
      const report = await invokeCmd<{ text_runs_excised: number; images_redacted: number }>(
        'slab_redact_true', {
        input: inputPath,
        output,
        // The fields are a box measured from the top-left corner.
        opts: {
          gray: 0,
          rects: rects.map((r) => ({
            page: r.page,
            left_pct: r.x,
            right_pct: r.x + r.w,
            top_pct: 100 - r.y,
            bottom_pct: 100 - r.y - r.h
          }))
        }
      });
      result = `Redacted. Removed ${report.text_runs_excised} text run(s) and ${report.images_redacted} image area(s).`;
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
    <h1 class="tool-title">Redact</h1>
    <p class="subtitle">Remove what is under each box and cover it in black. Boxes are in % of page size, measured from the top left.</p>
  </header>

  <FilePick path={inputPath} onpick={pickInput} disabled={busy} />


  <div class="row" role="group" aria-label="Rectangles">
    <span class="row-label">Rectangles</span>
    <div class="rect-list">
      {#each rects as r, i (i)}
        <div class="rect-row">
          <div class="field">
            <span class="lbl">Page</span>
            <input type="number" min="1" bind:value={r.page} aria-label="Page number for rectangle {i + 1}" />
          </div>
          <div class="field">
            <span class="lbl">X %</span>
            <input type="number" min="0" max="100" step="0.5" bind:value={r.x} aria-label="X percent for rectangle {i + 1}" />
          </div>
          <div class="field">
            <span class="lbl">Y % (top)</span>
            <input type="number" min="0" max="100" step="0.5" bind:value={r.y} aria-label="Y percent for rectangle {i + 1}" />
          </div>
          <div class="field">
            <span class="lbl">W %</span>
            <input type="number" min="0" max="100" step="0.5" bind:value={r.w} aria-label="Width percent for rectangle {i + 1}" />
          </div>
          <div class="field">
            <span class="lbl">H %</span>
            <input type="number" min="0" max="100" step="0.5" bind:value={r.h} aria-label="Height percent for rectangle {i + 1}" />
          </div>
          <button class="del" onclick={() => removeRect(i)} title="Remove">✕</button>
        </div>
      {/each}
      <button class="add" onclick={addRect}>+ Add rectangle</button>
    </div>
  </div>

  <div class="actions">
    <button class="primary" onclick={run} disabled={busy || !inputPath}>
      {busy ? 'Redacting…' : 'Redact'}
    </button>
  </div>

  {#if result}
    <ResultCard msg={result} saved={saved} />
  {/if}
  {#if error}
    <div class="result err">⚠ {error}</div>
  {/if}

  <div class="note">
    Text and image pixels under each box are removed from the saved copy, along with document
    metadata. Your original file is not changed.
  </div>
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
  .row-label {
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
  input[type="number"] {
    width: 100%;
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
  .rect-list {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }
  .rect-row {
    display: grid;
    grid-template-columns: repeat(5, 1fr) auto;
    gap: 0.5rem;
    align-items: end;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
  }
  .lbl {
    font-size: 0.6875rem;
    color: var(--muted);
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }
  .del {
    padding: 0.5rem 0.75rem;
    color: var(--muted);
  }
  .del:hover {
    color: #ff6b6b;
  }
  .add {
    align-self: flex-start;
    background: transparent;
    color: var(--accent-text);
    border-style: dashed;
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
  .note {
    padding: 0.75rem 1rem;
    background: rgba(251, 191, 36, 0.08);
    border-left: 2px solid rgba(251, 191, 36, 0.5);
    border-radius: 4px;
    color: var(--muted);
    font-size: 0.8125rem;
    line-height: 1.5;
  }
</style>
