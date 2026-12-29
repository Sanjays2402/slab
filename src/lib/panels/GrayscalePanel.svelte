<script lang="ts">
  import { invokeCmd } from '$lib/invoke';
  import { open as openDialog, save as saveDialog } from '$lib/dialog';
  import { isInTauri } from '$lib/tauri';

  let inputPath = $state('');
  let outputPath = $state('');
  let pagesText = $state('');
  let busy = $state(false);
  let result = $state('');
  let error = $state('');

  async function pickInput() {
    if (!isInTauri()) return;
    const sel = await openDialog({ filters: [{ name: 'PDF', extensions: ['pdf'] }] });
    if (typeof sel === 'string') inputPath = sel;
  }

  async function pickOutput() {
    if (!isInTauri()) return;
    const sel = await saveDialog({
      defaultPath: 'grayscale.pdf',
      filters: [{ name: 'PDF', extensions: ['pdf'] }]
    });
    if (typeof sel === 'string') outputPath = sel;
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
    if (!inputPath || !outputPath) {
      error = 'Pick input and output PDFs';
      return;
    }
    busy = true;
    try {
      const pages = parsePages(pagesText);
      const n = await invokeCmd<number>('slab_grayscale', {
        input: inputPath,
        output: outputPath,
        opts: { pages }
      });
      result = `Rewrote ${n} content stream${n === 1 ? '' : 's'} → ${outputPath}`;
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<div class="panel">
  <header>
    <h1 class="tool-title">Color → Grayscale</h1>
    <p class="subtitle">
      Convert RGB and CMYK fills/strokes to gray inside the PDF's content streams.
      Uses ITU-R BT.601 luminance (0.299R + 0.587G + 0.114B). Vector-true — no rasterization.
    </p>
  </header>

  <div class="row">
    <label for="gs-l1">Input PDF</label>
    <div class="path-row">
      <input id="gs-l1" type="text" bind:value={inputPath} placeholder="/path/to/input.pdf" aria-label="Input PDF path" />
      <button onclick={pickInput} disabled={!isInTauri()}>Browse</button>
    </div>
  </div>

  <div class="row">
    <label for="gs-l2">Output PDF</label>
    <div class="path-row">
      <input id="gs-l2" type="text" bind:value={outputPath} placeholder="/path/to/grayscale.pdf" aria-label="Output PDF path" />
      <button onclick={pickOutput} disabled={!isInTauri()}>Save as</button>
    </div>
  </div>

  <div class="row">
    <label for="gs-pages">Pages (1-based, comma-separated — empty = all)</label>
    <input id="gs-pages" type="text" bind:value={pagesText} placeholder="e.g. 1,2,5  (or leave blank for every page)" />
  </div>

  <div class="actions">
    <button class="primary" onclick={run} disabled={busy}>
      {busy ? 'Converting…' : 'Convert to Grayscale'}
    </button>
  </div>

  {#if result}
    <div class="result ok">✅ {result}</div>
  {/if}
  {#if error}
    <div class="result err">⚠ {error}</div>
  {/if}

  <div class="note">
    <strong>Note:</strong> This rewrites color operators in vector content. Embedded raster
    images are <em>not</em> converted in this pass — for those, use a future "Image Compress"
    pipeline. Text and shapes go gray instantly.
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
  .path-row { display: flex; gap: 0.5rem; }
  .path-row input { flex: 1; }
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
  .ok {
    background: color-mix(in srgb, var(--success) 10%, transparent);
    color: var(--success);
    border: 1px solid color-mix(in srgb, var(--success) 30%, transparent);
  }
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
