<script lang="ts">
  import FilePick from "$lib/components/FilePick.svelte";
  import ResultCard from "$lib/components/ResultCard.svelte";
  import ToolIcon from "$lib/components/ToolIcon.svelte";
  import { invoke } from '@tauri-apps/api/core';
  import { open as openDialog, save as saveDialog } from '$lib/dialog';
  import { isInTauri } from '$lib/tauri';

  type Report = {
    pages: number;
    chapters: number;
    headings: number;
    paragraphs: number;
    list_items: number;
    table_rows: number;
    bytes_written: number;
    duration_ms: number;
  };

  let inputPath = $state('');
  let title = $state('');
  let author = $state('');
  let language = $state('en');
  let splitOnH1 = $state(true);
  let detectTables = $state(true);
  let detectLists = $state(true);
  let busy = $state(false);
  let report: Report | null = $state(null);
  let outputPath = $state('');
  let error = $state('');

  const LANGUAGES = [
    { code: 'en', label: 'English' },
    { code: 'es', label: 'Español' },
    { code: 'fr', label: 'Français' },
    { code: 'de', label: 'Deutsch' },
    { code: 'it', label: 'Italiano' },
    { code: 'pt', label: 'Português' },
    { code: 'nl', label: 'Nederlands' },
    { code: 'ja', label: '日本語' },
    { code: 'zh', label: '中文' },
    { code: 'ko', label: '한국어' },
    { code: 'ru', label: 'Русский' },
    { code: 'ar', label: 'العربية' },
    { code: 'hi', label: 'हिन्दी' },
  ];

  function formatBytes(n: number): string {
    if (n < 1024) return `${n} B`;
    if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
    return `${(n / (1024 * 1024)).toFixed(2)} MB`;
  }

  function defaultTitleFromPath(p: string): string {
    const base = p.split(/[\\/]/).pop() ?? '';
    return base.replace(/\.pdf$/i, '');
  }

  async function pickInput() {
    if (!isInTauri()) {
      error = 'This tool needs the Slab desktop app.';
      return;
    }
    const sel = await openDialog({ filters: [{ name: 'PDF', extensions: ['pdf'] }] });
    if (typeof sel === 'string') {
      inputPath = sel;
      if (!title) title = defaultTitleFromPath(sel);
      report = null;
      outputPath = '';
      error = '';
    }
  }

  async function convert() {
    if (!inputPath) return;
    if (!isInTauri()) {
      error = 'EPUB conversion runs in the desktop app — file system access required.';
      return;
    }
    const base = inputPath.replace(/\.pdf$/i, '');
    const suggested = `${base}.epub`;
    const out = await saveDialog({
      defaultPath: suggested,
      filters: [{ name: 'EPUB', extensions: ['epub'] }],
    });
    if (typeof out !== 'string') return;

    busy = true;
    error = '';
    report = null;
    outputPath = '';
    try {
      const args: Record<string, unknown> = {
        input: inputPath,
        output: out,
        detectTables,
        detectLists,
        splitOnH1,
        language,
        title: title || null,
        author: author || null,
      };
      const res = await invoke<{ kind?: string; value?: Report; message?: string }>(
        'slab_bind_to_epub',
        args,
      );
      // eslint-disable-next-line @typescript-eslint/no-explicit-any
      const r = res as any;
      if (r.kind === 'ok' || r.value) {
        report = (r.value ?? r) as Report;
        outputPath = out;
      } else if (r.kind === 'err' || r.message) {
        error = r.message ?? 'Conversion failed.';
      } else {
        report = r as Report;
        outputPath = out;
      }
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }


</script>

<div class="panel">
  <header>
    <h1 class="tool-title">Bind <span class="tool-tag">PDF → EPUB 3</span></h1>
    <p class="subtitle">
      Drop a research paper, novel, or long-form article. Get a reflowable
      EPUB 3 for your e-reader, made offline on your computer.
    </p>
  </header>

  {#if inputPath}
    <FilePick path={inputPath} onpick={pickInput} disabled={busy} />
  {:else}
    <button type="button" class="dropzone" onclick={pickInput} disabled={busy}>
      <span class="dropzone-flow" aria-hidden="true">
        <span class="dz-icon"><ToolIcon id="extract" size={24} /></span>
        <span class="dz-arrow">→</span>
        <span class="dz-icon"><ToolIcon id="bind" size={24} /></span>
      </span>
      <span class="dz-title">Turn your PDF into an e-book.</span>
      <span class="dz-hint">Drop a PDF here, get a reflowable <code>.epub</code> back. Offline. Free. No
      cloud, no token limits, no upload.</span>
    </button>
  {/if}

  <div class="meta-grid">
    <label>
      Book title
      <input
        type="text"
        bind:value={title}
        placeholder="(defaults to PDF filename)"
        disabled={busy}
      />
    </label>
    <label>
      Author
      <input
        type="text"
        bind:value={author}
        placeholder="(optional — read from PDF metadata)"
        disabled={busy}
      />
    </label>
    <label>
      Language
      <select bind:value={language} disabled={busy}>
        {#each LANGUAGES as l}
          <option value={l.code}>{l.label} ({l.code})</option>
        {/each}
      </select>
    </label>
  </div>

  <details class="opts">
    <summary>Conversion options</summary>
    <div class="opts-grid">
      <label class="cb">
        <input type="checkbox" bind:checked={splitOnH1} disabled={busy} />
        Split each H1 into its own chapter
      </label>
      <label class="cb">
        <input type="checkbox" bind:checked={detectTables} disabled={busy} />
        Detect tables
      </label>
      <label class="cb">
        <input type="checkbox" bind:checked={detectLists} disabled={busy} />
        Detect bullet / numbered lists
      </label>
    </div>
  </details>

  <div class="actions">
    <button class="primary" onclick={convert} disabled={!inputPath || busy}>
      {busy ? 'Binding…' : 'Convert to EPUB'}
    </button>
  </div>

  {#if error}
    <div class="error"><strong>Error:</strong> {error}</div>
  {/if}

  {#if report && outputPath}
    <div class="result">
      <ResultCard msg="E-book saved." saved={[outputPath]} />
      <div class="stats-grid">
        <div class="stat">
          <div class="stat-value">{report.pages}</div>
          <div class="stat-label">pages</div>
        </div>
        <div class="stat">
          <div class="stat-value">{report.chapters}</div>
          <div class="stat-label">chapters</div>
        </div>
        <div class="stat">
          <div class="stat-value">{report.headings}</div>
          <div class="stat-label">headings</div>
        </div>
        <div class="stat">
          <div class="stat-value">{report.paragraphs}</div>
          <div class="stat-label">paragraphs</div>
        </div>
        <div class="stat">
          <div class="stat-value">{report.list_items}</div>
          <div class="stat-label">list items</div>
        </div>
        <div class="stat">
          <div class="stat-value">{report.table_rows}</div>
          <div class="stat-label">table rows</div>
        </div>
        <div class="stat">
          <div class="stat-value">{formatBytes(report.bytes_written)}</div>
          <div class="stat-label">file size</div>
        </div>
        <div class="stat">
          <div class="stat-value">{report.duration_ms} ms</div>
          <div class="stat-label">bind time</div>
        </div>
      </div>
      <p class="result-hint">
        Open the <code>.epub</code> in any e-book app,
        or copy it to your e-reader over USB. It's spec-compliant EPUB 3 with semantic
        XHTML5 and reflow-friendly CSS.
      </p>
    </div>
  {/if}
</div>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .dz-arrow {
    color: var(--text-2);
    font-size: 20px;
  }
  .meta-grid label {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 13px;
    color: var(--text-2);
  }
  .meta-grid {
    display: grid;
    grid-template-columns: 1fr 1fr 160px;
    gap: 12px;
  }
  .meta-grid input,
  .meta-grid select {
    padding: 8px 10px;
    border: 1px solid var(--border);
    border-radius: 6px;
    font-size: 13px;
    background: var(--bg-2);
  }
  .opts {
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 8px 12px;
  }
  .opts summary {
    cursor: pointer;
    font-size: 13px;
    color: var(--text-2);
  }
  .opts-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 8px 16px;
    padding-top: 8px;
  }
  .cb {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
  }
  .actions {
    display: flex;
    gap: 10px;
  }
  button {
    padding: 8px 16px;
    border-radius: 6px;
    font-size: 13px;
    border: 1px solid var(--border);
    background: var(--bg-3);
    cursor: pointer;
  }
  button.primary {
    background: var(--accent);
    color: var(--accent-ink);
    border-color: var(--accent);
    font-weight: 600;
  }
  button:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .error {
    padding: 12px;
    border-radius: 8px;
    background: color-mix(in srgb, var(--danger) 10%, transparent);
    color: var(--danger);
    font-size: 13px;
  }
  .result {
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 20px;
    background: var(--bg-2);
  }
  .stats-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(110px, 1fr));
    gap: 12px;
    margin-bottom: 12px;
  }
  .stat {
    padding: 10px;
    border-radius: 8px;
    background: var(--bg-3);
    text-align: center;
  }
  .stat-value {
    font-size: 18px;
    font-weight: 600;
  }
  .stat-label {
    font-size: 11px;
    color: var(--text-2);
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }
  .result-hint {
    margin: 0;
    font-size: 13px;
    color: var(--text-2);
    line-height: 1.5;
  }
  code {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 12px;
    background: var(--bg-3);
    padding: 2px 4px;
    border-radius: 3px;
  }
</style>
