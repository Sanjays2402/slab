import { defineConfig } from "vite";
import { sveltekit } from "@sveltejs/kit/vite";
import pkg from "./package.json" with { type: "json" };
import { cpSync } from "node:fs";
import { fileURLToPath } from "node:url";

// pdf.js fetches its image decoders by file name while drawing, so they are
// served as plain files. Copying them from the installed package keeps their
// version in step with the library. (quickjs runs PDF scripts, which Slab
// does not do.)
cpSync(
  fileURLToPath(new URL("./node_modules/pdfjs-dist/wasm", import.meta.url)),
  fileURLToPath(new URL("./static/pdfjs-wasm", import.meta.url)),
  { recursive: true, filter: (source) => !source.includes("quickjs") },
);

const host = process.env.TAURI_DEV_HOST;

// https://vite.dev/config/
export default defineConfig(async () => ({
  plugins: [sveltekit()],

  // Inject build-time constants. Surfaces in client code as `__APP_VERSION__`.
  define: {
    __APP_VERSION__: JSON.stringify(pkg.version),
  },

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },
}));
