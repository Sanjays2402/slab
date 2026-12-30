<script lang="ts">
  import ResultCard from "$lib/components/ResultCard.svelte";
  import { invokeCmd } from '$lib/invoke';
  import { chooseOutput } from '$lib/dialog';
  import { isInTauri } from '$lib/tauri';

  const SAMPLE = `# Welcome to Slab

This is a **Markdown** to *PDF* converter built right into the app.

## Features

- Headings (H1–H6)
- **Bold**, *italic*, \`code\`
- Bullet & numbered lists
- Block code & blockquotes
- Auto pagination

> No fonts get embedded — output stays tiny.

---

Try editing this and clicking **Convert**.
`;

  let markdown = $state(SAMPLE);
  let pageSize = $state<'A4' | 'Letter' | 'Legal'>('A4');
  let saved = $state<string[]>([]);
  let busy = $state(false);
  let result = $state('');
  let error = $state('');

  async function run() {
    error = '';
    result = '';
    if (!isInTauri()) {
      error = 'This tool needs the Slab desktop app.';
      return;
    }
    if (!markdown.trim()) {
      error = 'Markdown is empty';
      return;
    }
    try {
      const output = await chooseOutput('', '');
      if (!output) return;
      busy = true;
      saved = [];
      const n = await invokeCmd<number>('slab_md2pdf', {
        output,
        opts: { markdown, page_size: pageSize }
      });
      result = `Wrote ${n} page${n === 1 ? '' : 's'}`;
      saved = [output];
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  let charCount = $derived(markdown.length);
  let lineCount = $derived(markdown.split('\n').length);
</script>

<div class="panel">
  <header>
    <h1 class="tool-title">Markdown → PDF</h1>
    <p class="subtitle">Convert Markdown text directly into a clean, lightweight PDF. No font embedding — output is tiny.</p>
  </header>

  <div class="row editor-row">
    <label for="md-source">Markdown source <span class="muted">({charCount} chars · {lineCount} lines)</span></label>
    <textarea id="md-source" bind:value={markdown} spellcheck="false"></textarea>
  </div>

  <div class="row inline">
    <div class="field">
      <label for="md-page-size">Page size</label>
      <select id="md-page-size" bind:value={pageSize}>
        <option value="A4">A4</option>
        <option value="Letter">US Letter</option>
        <option value="Legal">US Legal</option>
      </select>
    </div>
  </div>


  <div class="actions">
    <button class="primary" onclick={run} disabled={busy}>
      {busy ? 'Converting…' : 'Convert to PDF'}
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
  .row.inline {
    flex-direction: row;
    gap: 1rem;
  }
  .editor-row textarea {
    min-height: 320px;
    padding: 0.75rem;
    background: var(--bg-2);
    border: 1px solid var(--border);
    border-radius: 6px;
    color: var(--text);
    font-family: ui-monospace, "SF Mono", "Menlo", monospace;
    font-size: 0.8125rem;
    line-height: 1.5;
    resize: vertical;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 0.375rem;
    min-width: 160px;
  }
  label {
    color: var(--muted);
    font-size: 0.8125rem;
    font-weight: 500;
  }
  .muted {
    color: var(--muted);
    font-weight: 400;
    font-size: 0.75rem;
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
  .result {
    padding: 0.75rem 1rem;
    border-radius: 6px;
    font-size: 0.875rem;
  }
  .err {
    background: color-mix(in srgb, var(--danger) 10%, transparent);
    color: var(--danger);
    border: 1px solid color-mix(in srgb, var(--danger) 30%, transparent);
  }
</style>
