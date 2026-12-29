import { defineConfig, normalizePath } from "vite";
// @ts-expect-error type error without @types/node package
import { fileURLToPath } from "node:url";
import { sveltekit } from "@sveltejs/kit/vite";
// @ts-expect-error type error without @types/node package
import process from "node:process";
const host = process.env.TAURI_DEV_HOST;

// Dva moduly, které kód programu dostane přes vlastní obal z features/diagnostics:
// - volání jádra se zapisují do posledních akcí v popisu chyby,
// - dvakrát stejná položka v {#each … (klíč)} nezastaví vykreslování (jen v komponentách .svelte).
/** @param {string} name */
const own = (name) => normalizePath(fileURLToPath(new URL(`./src/lib/features/diagnostics/${name}`, import.meta.url)));
const INVOKE = own("invoke.ts");
const SVELTE = own("svelte.js");
const ownModules = {
  name: "atavia-own-modules",
  enforce: /** @type {const} */ ("pre"),
  /** @param {string} id @param {string | undefined} importer */
  resolveId(id, importer) {
    if (!importer || importer === INVOKE || importer === SVELTE || importer.includes("/node_modules/")) return null;
    if (id === "@tauri-apps/api/core") return INVOKE;
    if (id === "svelte/internal/client" && /\.svelte(\?|$)/.test(importer)) return SVELTE;
    return null;
  },
};

// https://vite.dev/config/
export default defineConfig(() => ({
  plugins: [ownModules, sveltekit()],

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
    // písma stromu jsou u jádra (features/tree-font)
    fs: { allow: ["../crates/atavia-core/fonts"] },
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
