<script lang="ts">
  import FilePick from "$lib/components/FilePick.svelte";
  import ResultCard from "$lib/components/ResultCard.svelte";
  import ToolIcon from "$lib/components/ToolIcon.svelte";
  import { invoke } from '@tauri-apps/api/core';
  import { open as openDialog, save as saveDialog } from '$lib/dialog';
  import { isInTauri } from '$lib/tauri';

  type Report = {
    pages: number;
    paragraphs: number;
    headings: number;
    list_items: number;
    table_rows: number;
    bytes_written: number;
    duration_ms: number;
  };

  let inputPath = $state('');
  let busy = $state(false);
  let report: Report | null = $state(null);
  let outputPath = $state('');
  let error = $state('');

  function formatBytes(n: number): string {
    if (n < 1024) return `${n} B`;
    if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
    return `${(n / (1024 * 1024)).toFixed(2)} MB`;
  }

  async function pickInput() {
    if (!isInTauri()) {
      error = 'This tool needs the Slab desktop app.';
      return;
    }
    const sel = await openDialog({ filters: [{ name: 'PDF', extensions: ['pdf'] }] });
    if (typeof sel === 'string') {
      inputPath = sel;
      report = null;
      outputPath = '';
      error = '';
    }
  }

  async function convert() {
    if (!inputPath) return;
    if (!isInTauri()) {
      error = 'Reflow runs in the desktop app — file system access required.';
      return;
    }
    // Default output: source.pdf -> source.docx alongside the input.
    const base = inputPath.replace(/\.pdf$/i, '');
    const suggested = `${base}.docx`;
    const out = await saveDialog({
      defaultPath: suggested,
      filters: [{ name: 'Word document', extensions: ['docx'] }],
    });
    if (typeof out !== 'string') return;

    busy = true;
    error = '';
    report = null;
    outputPath = '';
    try {
      const res = await invoke<{ kind?: string; value?: Report; message?: string }>(
        'slab_reflow_to_docx',
        { input: inputPath, output: out }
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
    <h1 class="tool-title">Reflow <span class="tool-tag">PDF → Word</span></h1>
    <p class="subtitle">
      Turn any PDF into a fully editable Word document. It happens on your computer, and nothing
      is uploaded.
    </p>
  </header>

  {#if inputPath}
    <FilePick path={inputPath} onpick={pickInput} disabled={busy} />
  {:else}
    <button type="button" class="dropzone" onclick={pickInput} disabled={busy}>
      <span class="dropzone-flow" aria-hidden="true">
        <span class="dz-icon"><ToolIcon id="extract" size={24} /></span>
        <span class="dz-arrow">→</span>
        <span class="dz-icon"><ToolIcon id="reflow" size={24} /></span>
      </span>
      <span class="dz-title">Drop a PDF here, get a .docx back.</span>
      <span class="dz-hint">Headings, bullets, numbered lists and tables come through. Pure offline — no cloud,
      no telemetry, no upload limits.</span>
    </button>
  {/if}

  <div class="actions">
    <button class="primary" onclick={convert} disabled={!inputPath || busy}>
      {busy ? 'Converting…' : 'Convert to Word (.docx)'}
    </button>
  </div>

  {#if error}
    <div class="error"><strong>Error:</strong> {error}</div>
  {/if}

  {#if report && outputPath}
    <div class="result">
      <ResultCard msg="Word document saved." saved={[outputPath]} />
      <div class="stats-grid">
        <div class="stat">
          <div class="stat-value">{report.pages}</div>
          <div class="stat-label">pages</div>
        </div>
        <div class="stat">
          <div class="stat-value">{report.paragraphs}</div>
          <div class="stat-label">paragraphs</div>
        </div>
        <div class="stat">
          <div class="stat-value">{report.headings}</div>
          <div class="stat-label">headings</div>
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
          <div class="stat-label">conversion time</div>
        </div>
      </div>
      <p class="result-hint">
        Open the file in Word or any app that reads .docx files.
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
</style>
