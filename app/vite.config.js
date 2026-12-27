import { defineConfig, normalizePath } from "vite";
// @ts-expect-error type error without @types/node package
import { fileURLToPath } from "node:url";
import { sveltekit } from "@sveltejs/kit/vite";
// @ts-expect-error type error without @types/node package
import process from "node:process";
const host = process.env.TAURI_DEV_HOST;

// Volání jádra z kódu programu jdou přes features/diagnostics/invoke.ts, která je zapisuje
// do posledních akcí v popisu chyby.
const INVOKE = normalizePath(fileURLToPath(new URL("./src/lib/features/diagnostics/invoke.ts", import.meta.url)));
const recordInvoke = {
  name: "atavia-record-invoke",
  enforce: /** @type {const} */ ("pre"),
  /** @param {string} id @param {string | undefined} importer */
  resolveId(id, importer) {
    if (id !== "@tauri-apps/api/core" || !importer || importer === INVOKE || importer.includes("/node_modules/")) return null;
    return INVOKE;
  },
};

// https://vite.dev/config/
export default defineConfig(() => ({
  plugins: [recordInvoke, sveltekit()],

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  build: {
    // Mapy zdrojů jen pro .github/scripts/stack.mjs, do programu nepatří.
    sourcemap: process.env.ATAVIA_SOURCEMAP ? /** @type {const} */ ("hidden") : false,
    // Názvy funkcí zůstávají (stažení je o 0,1 MB větší), aby stopa v popisu chyby šla číst.
    rolldownOptions: { output: { minify: { mangle: false, compress: true, codegen: true } } },
  },
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: host || "127.0.0.1",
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
