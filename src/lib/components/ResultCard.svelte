<script lang="ts">
  // What a tool says when it is done. With saved files it offers the next step.
  import SavedFiles from "$lib/components/SavedFiles.svelte";

  let { msg, saved = [] }: { msg: string; saved?: string[] } = $props();
</script>

{#if saved.length > 0}
  <SavedFiles paths={saved} message={msg} />
{:else}
  <div class="status ok" role="status">✓ {msg}</div>
{/if}
