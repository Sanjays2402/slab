<script lang="ts">
  import { invokeCmd } from '$lib/invoke';
  import { open as openDialog, save as saveDialog } from '$lib/dialog';
  import { isInTauri } from '$lib/tauri';

  type Preset = { id: string; label: string; description: string };
  const PRESETS: Preset[] = [
    { id: 'email', label: 'Email addresses', description: 'name@domain.com style' },
    { id: 'ssn',   label: 'US SSN',          description: 'XXX-XX-XXXX' },
    { id: 'phone', label: 'Phone numbers',   description: 'NANP (US/Canada) format' },
    { id: 'cc',    label: 'Credit cards',    description: '16-digit card numbers' }
  ];

  let inputPath = $state('');
  let outputPath = $state('');
  let selected: Record<string, boolean> = $state({ email: true, ssn: true, phone: false, cc: false });
  let customPatterns: string[] = $state([]);
  let newPattern = $state('');
  let gray = $state(0);
  let busy = $state(false);
  let result = $state('');
  let error = $state('');

  function addPattern() {
    const p = newPattern.trim();
    if (!p) return;
    customPatterns = [...customPatterns, p];
    newPattern = '';
  }
  function removePattern(i: number) {
    customPatterns = customPatterns.filter((_, idx) => idx !== i);
  }

  async function pickInput() {
    if (!isInTauri()) return;
    const sel = await openDialog({ filters: [{ name: 'PDF', extensions: ['pdf'] }] });
    if (typeof sel === 'string') inputPath = sel;
  }
  async function pickOutput() {
    if (!isInTauri()) return;
    const sel = await saveDialog({
      defaultPath: 'redacted.pdf',
      filters: [{ name: 'PDF', extensions: ['pdf'] }]
    });
    if (typeof sel === 'string') outputPath = sel;
  }

  async function run() {
    error = '';
    result = '';
    if (!inputPath || !outputPath) {
      error = 'Pick input and output PDFs';
      return;
    }
    const presets = Object.entries(selected).filter(([, v]) => v).map(([k]) => k);
    if (presets.length === 0 && customPatterns.length === 0) {
      error = 'Select at least one preset or add a custom pattern';
      return;
    }
    busy = true;
    try {
      const n = await invokeCmd<number>('slab_auto_redact', {
        input: inputPath,
        output: outputPath,
        opts: { presets, patterns: customPatterns, gray }
      });
      result = n === 0
        ? `No matches found. Copy of input written → ${outputPath}`
        : `Redacted ${n} match${n === 1 ? '' : 'es'} → ${outputPath}`;
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<div class="panel">
  <header>
    <h1 class="tool-title">Auto-Redact</h1>
    <p class="subtitle">
      Find emails, phone numbers, SSNs, card numbers or your own patterns, delete the matching
      text from the file, and leave a solid bar in its place.
    </p>
  </header>

  <div class="row">
    <span class="row-label">Input PDF</span>
    <div class="path-row">
      <input type="text" bind:value={inputPath} placeholder="/path/to/input.pdf" aria-label="Input PDF path" />
      <button onclick={pickInput} disabled={!isInTauri()}>Browse</button>
    </div>
  </div>

  <div class="row">
    <span class="row-label">Output PDF</span>
    <div class="path-row">
      <input type="text" bind:value={outputPath} placeholder="/path/to/redacted.pdf" aria-label="Output PDF path" />
      <button onclick={pickOutput} disabled={!isInTauri()}>Save as</button>
    </div>
  </div>

  <div class="row" role="group" aria-label="Built-in Presets">
    <span class="row-label">Built-in Presets</span>
    <div class="preset-grid">
      {#each PRESETS as p (p.id)}
        <label class="preset">
          <input type="checkbox" bind:checked={selected[p.id]} />
          <div class="preset-text">
            <div class="preset-label">{p.label}</div>
            <div class="preset-desc">{p.description}</div>
          </div>
        </label>
      {/each}
    </div>
  </div>

  <div class="row" role="group" aria-label="Custom Regex Patterns">
    <span class="row-label">Custom Regex Patterns</span>
    <div class="pattern-input-row">
      <input
        type="text"
        bind:value={newPattern}
        placeholder="e.g. \bACME-\d{6}\b"
        aria-label="Custom regex pattern"
        onkeydown={(e) => e.key === 'Enter' && addPattern()}
      />
      <button onclick={addPattern}>Add</button>
    </div>
    {#if customPatterns.length > 0}
      <div class="pattern-list">
        {#each customPatterns as p, i (p)}
          <div class="pattern-pill">
            <code>{p}</code>
            <button class="pill-del" onclick={() => removePattern(i)} title="Remove">✕</button>
          </div>
        {/each}
      </div>
    {/if}
  </div>

  <div class="row inline">
    <div class="field">
      <label>
        <span class="row-label">Bar Color (gray)</span>
        <input type="range" min="0" max="1" step="0.05" bind:value={gray} />
      </label>
      <span class="muted">{(gray * 100).toFixed(0)}% — {gray === 0 ? 'pure black' : gray === 1 ? 'white' : 'gray'}</span>
    </div>
  </div>

  <div class="actions">
    <button class="primary" onclick={run} disabled={busy}>
      {busy ? 'Scanning…' : 'Find & Redact'}
    </button>
  </div>

  {#if result}
    <div class="result ok">✅ {result}</div>
  {/if}
  {#if error}
    <div class="result err">⚠ {error}</div>
  {/if}

  <div class="note">
    <strong>Text inside pictures isn't searched.</strong> Run OCR on a scanned PDF first, and
    look through the result before you share it.
  </div>
</div>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }
  .row { display: flex; flex-direction: column; gap: 0.375rem; }
  .row.inline { flex-direction: row; gap: 1rem; }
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
  .preset-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.5rem;
  }
  .preset {
    display: flex;
    gap: 0.5rem;
    padding: 0.625rem 0.75rem;
    background: var(--bg-2);
    border: 1px solid var(--border);
    border-radius: 6px;
    cursor: pointer;
    align-items: flex-start;
  }
  .preset:hover { background: var(--bg-3); }
  .preset input { margin-top: 0.125rem; }
  .preset-text { display: flex; flex-direction: column; gap: 0.125rem; }
  .preset-label { color: var(--text); font-size: 0.875rem; font-weight: 500; }
  .preset-desc { color: var(--muted); font-size: 0.75rem; }
  .pattern-input-row { display: flex; gap: 0.5rem; }
  .pattern-input-row input { flex: 1; font-family: ui-monospace, monospace; }
  .pattern-list { display: flex; flex-wrap: wrap; gap: 0.375rem; margin-top: 0.5rem; }
  .pattern-pill {
    display: flex;
    align-items: center;
    gap: 0.375rem;
    padding: 0.25rem 0.5rem;
    background: var(--bg-2);
    border: 1px solid var(--border);
    border-radius: 4px;
    font-size: 0.8125rem;
  }
  .pattern-pill code {
    font-family: ui-monospace, monospace;
    color: var(--text);
  }
  .pill-del {
    padding: 0 0.25rem;
    background: transparent;
    border: none;
    color: var(--muted);
    font-size: 0.75rem;
  }
  .pill-del:hover { color: var(--danger); }
  .field { display: flex; flex-direction: column; gap: 0.25rem; min-width: 200px; }
  .muted { color: var(--muted); font-size: 0.75rem; }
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
