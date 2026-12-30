<script lang="ts">
  import FilePick from "$lib/components/FilePick.svelte";
  import ResultCard from "$lib/components/ResultCard.svelte";
  import ToolIcon from "$lib/components/ToolIcon.svelte";
  import { invoke } from '@tauri-apps/api/core';
  import { open as openDialog, save as saveDialog } from '$lib/dialog';
  import { isInTauri } from '$lib/tauri';

  type Report = {
    pages: number;
    sheets: number;
    tables: number;
    rows: number;
    cells: number;
    numericCells: number;
    dateCells: number;
    bytesWritten: number;
    durationMs: number;
  };

  let inputPath = $state('');
  let busy = $state(false);
  let report: Report | null = $state(null);
  let outputPath = $state('');
  let error = $state('');

  // Three knobs — sensible defaults match the Rust side.
  let typeNumbers = $state(true);
  let typeDates = $state(true);
  let includeNonTableText = $state(false);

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
      error = 'Tabulate runs in the desktop app — file system access required.';
      return;
    }
    const base = inputPath.replace(/\.pdf$/i, '');
    const suggested = `${base}.xlsx`;
    const out = await saveDialog({
      defaultPath: suggested,
      filters: [{ name: 'Excel workbook', extensions: ['xlsx'] }],
    });
    if (typeof out !== 'string') return;

    busy = true;
    error = '';
    report = null;
    outputPath = '';
    try {
      const res = await invoke<{ kind?: string; value?: Report; message?: string }>(
        'slab_tabulate_to_xlsx',
        {
          input: inputPath,
          output: out,
          typeNumbers,
          typeDates,
          includeNonTableText,
        }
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
    <h1 class="tool-title">Tabulate <span class="tool-tag">PDF → Excel</span></h1>
    <p class="subtitle">
      Detect every table in a PDF and emit a real Excel workbook — one sheet per page,
      numbers typed as numbers, dates as dates, ready for formulas.
    </p>
  </header>

  {#if inputPath}
    <FilePick path={inputPath} onpick={pickInput} disabled={busy} />
  {:else}
    <button type="button" class="dropzone" onclick={pickInput} disabled={busy}>
      <span class="dropzone-flow" aria-hidden="true">
        <span class="dz-icon"><ToolIcon id="extract" size={24} /></span>
        <span class="dz-arrow">→</span>
        <span class="dz-icon"><ToolIcon id="tabulate" size={24} /></span>
      </span>
      <span class="dz-title">Drop a PDF here, get an .xlsx back.</span>
      <span class="dz-hint">Detects aligned-column tables, types numbers and dates, preserves headers.
      Open the result in Excel or any spreadsheet app.</span>
    </button>
  {/if}

  <div class="knobs">
    <label class="knob">
      <input type="checkbox" bind:checked={typeNumbers} />
      <div>
        <div class="knob-label">Type numbers</div>
        <div class="knob-help">Parse "$1,234.50", "12.5%", "(1,200)" as numeric cells.</div>
      </div>
    </label>
    <label class="knob">
      <input type="checkbox" bind:checked={typeDates} />
      <div>
        <div class="knob-label">Type dates</div>
        <div class="knob-help">Parse ISO 8601, US, EU and long-month formats as date cells.</div>
      </div>
    </label>
    <label class="knob">
      <input type="checkbox" bind:checked={includeNonTableText} />
      <div>
        <div class="knob-label">Include body text</div>
        <div class="knob-help">Add a "Body Text" sheet with non-table paragraphs.</div>
      </div>
    </label>
  </div>

  <div class="actions">
    <button class="primary" onclick={convert} disabled={!inputPath || busy}>
      {busy ? 'Converting…' : 'Convert to Excel (.xlsx)'}
    </button>
  </div>

  {#if error}
    <div class="error"><strong>Error:</strong> {error}</div>
  {/if}

  {#if report && outputPath}
    <div class="result">
      <ResultCard msg="Workbook saved." saved={[outputPath]} />
      <div class="stats-grid">
        <div class="stat">
          <div class="stat-value">{report.sheets}</div>
          <div class="stat-label">sheets</div>
        </div>
        <div class="stat">
          <div class="stat-value">{report.tables}</div>
          <div class="stat-label">tables</div>
        </div>
        <div class="stat">
          <div class="stat-value">{report.rows}</div>
          <div class="stat-label">rows</div>
        </div>
        <div class="stat">
          <div class="stat-value">{report.cells}</div>
          <div class="stat-label">cells</div>
        </div>
        <div class="stat">
          <div class="stat-value">{report.numericCells}</div>
          <div class="stat-label">typed numbers</div>
        </div>
        <div class="stat">
          <div class="stat-value">{report.dateCells}</div>
          <div class="stat-label">typed dates</div>
        </div>
        <div class="stat">
          <div class="stat-value">{formatBytes(report.bytesWritten)}</div>
          <div class="stat-label">file size</div>
        </div>
        <div class="stat">
          <div class="stat-value">{report.durationMs} ms</div>
          <div class="stat-label">conversion time</div>
        </div>
      </div>
      <p class="result-hint">
        Open it in Excel or any spreadsheet app — it's a real OOXML workbook with typed cells and a date number-format style. Formulas can reference
        any cell directly.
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
  .knobs {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 10px;
    padding: 12px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--bg-3);
  }
  .knob {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    cursor: pointer;
    font-size: 13px;
  }
  .knob input[type='checkbox'] {
    margin-top: 2px;
  }
  .knob-label {
    font-weight: 600;
    margin-bottom: 2px;
  }
  .knob-help {
    color: var(--text-2);
    font-size: 12px;
    line-height: 1.4;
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
