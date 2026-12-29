<script lang="ts">
  import { toolIcons } from "$lib/toolIcons";

  let { id, size = 16 }: { id: string; size?: number } = $props();
  const Icon = $derived(toolIcons[id] ?? toolIcons["choose-file"]);
</script>

<Icon {size} strokeWidth={1.75} aria-hidden="true" />
