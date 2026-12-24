<script lang="ts">
  // Špendlík za místem události: otevře místo na Mapy.com, podle souřadnic ze Správy míst,
  // jinak podle názvu (s nadřazeným místem kvůli stejnojmenným obcím).
  import { invoke } from "@tauri-apps/api/core";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import type { PlaceInfo } from "./types";
  import { mapyUrl } from "./mapy";
  import { tx } from "./texts";

  let { place, onerror = undefined }: { place: string; onerror?: (message: string) => void } = $props();

  async function open() {
    const name = place.trim();
    const places = await invoke<PlaceInfo[]>("places_overview").catch(() => [] as PlaceInfo[]);
    const p = places.find((x) => x.data.name === name);
    const url = mapyUrl(p ? { name, lat: p.data.lat, lon: p.data.lon, parents: p.parents } : { name, lat: null, lon: null });
    openUrl(url).catch((err) => (onerror ? onerror(String(err)) : console.error(err)));
  }
</script>

<button type="button" class="pin" tabindex="-1" data-side title={tx().mapy} aria-label={tx().mapy} onclick={open}
  ><svg width="13" height="13" viewBox="0 0 24 24" aria-hidden="true"
    ><path d="M20 10c0 5-8 12-8 12s-8-7-8-12a8 8 0 0 1 16 0Z" /><circle cx="12" cy="10" r="3" /></svg
  ></button
>

<style>
  .pin {
    flex: none;
    border: none;
    background: transparent;
    padding: 0 0.15rem;
    cursor: pointer;
    color: var(--muted, #888);
    vertical-align: -1px;
    opacity: 0.6;
  }
  .pin:hover { opacity: 1; color: inherit; }
  .pin svg { fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
</style>
