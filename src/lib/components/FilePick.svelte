<script lang="ts">
  // The "which file?" row at the top of a tool. Files can also be dropped on it.
  import { basename } from "$lib/types";

  let {
    label = "PDF",
    path,
    onpick,
    disabled = false,
    action = "Choose PDF",
  }: {
    label?: string;
    path: string;
    onpick: () => void;
    disabled?: boolean;
    action?: string;
  } = $props();
</script>

<div class="file-card">
  <div class="slot">
    <div class="file-name">{label}</div>
    <div class="file-meta" title={path}>{path ? basename(path) : "Nothing chosen yet"}</div>
  </div>
  <button type="button" onclick={onpick} {disabled}>{path ? "Change" : action}</button>
</div>

<style>
  .slot { min-width: 0; }
  .file-meta { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  button { flex-shrink: 0; }
</style>
