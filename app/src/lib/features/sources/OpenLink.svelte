<script lang="ts">
  // Malé tlačítko ↗ vedle políčka s adresou: otevře odkaz v prohlížeči, jen je-li adresa platná (http/https).
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { safeUrl } from "./state.svelte";
  import { tx } from "./texts";

  let { url }: { url: string | null | undefined } = $props();
  const target = $derived(safeUrl(url ?? ""));
</script>

<button
  type="button"
  class="open-link"
  disabled={!target}
  title={tx().openLink}
  aria-label={tx().openLink}
  onclick={() => target && openUrl(target).catch((e) => console.error(e))}
>↗</button>

<style>
  .open-link { flex: none; border: none; background: transparent; color: var(--accent); padding: 0.2rem 0.35rem; font-size: 0.95rem; }
  .open-link:disabled { color: var(--muted); opacity: 0.4; cursor: default; }
</style>
