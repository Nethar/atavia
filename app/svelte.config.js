// Tauri doesn't have a Node.js server to do proper SSR
// so we use adapter-static with a fallback to index.html to put the site in SPA mode
// See: https://svelte.dev/docs/kit/single-page-apps
// See: https://v2.tauri.app/start/frontend/sveltekit/ for more info
import { readFileSync } from "node:fs";
import adapter from "@sveltejs/adapter-static";
import { vitePreprocess } from "@sveltejs/vite-plugin-svelte";

/** @type {import('@sveltejs/kit').Config} */
const config = {
  preprocess: vitePreprocess(),
  kit: {
    // Místo času sestavení číslo verze: stejný kód pak dá pokaždé stejné soubory a popis chyby
    // od uživatele jde převést na řádky zdroje (.github/scripts/stack.mjs).
    version: { name: JSON.parse(readFileSync(new URL("./package.json", import.meta.url), "utf8")).version },
    adapter: adapter({
      fallback: "index.html",
    }),
  },
};

export default config;
