// Carry a file from one tool to the next. The page listens for this event,
// opens the tool and hands it the file (see +page.svelte and fileDrop.ts).

export const USE_FILE = "slab:use-file";
export type UseFile = { path: string; tool: string };

export function useFile(path: string, tool: string): void {
  window.dispatchEvent(new CustomEvent<UseFile>(USE_FILE, { detail: { path, tool } }));
}
