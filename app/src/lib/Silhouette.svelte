<script lang="ts">
  // Silueta osoby bez portrétu: muž, žena (delší vlasy) nebo neznámé pohlaví; barvu bere z `color`.
  import type { Sex } from "./types";
  let { sex }: { sex: Sex | string | null | undefined } = $props();
</script>

<svg class="silhouette" viewBox="0 0 100 100" preserveAspectRatio="xMidYMax meet" aria-hidden="true" data-sex={sex ?? "Unknown"}>
  {#if sex === "Female"}
    <path d="M29 44 C27 18 73 18 71 44 L74 70 L26 70 Z" />
  {/if}
  <circle cx="50" cy="40" r="18" />
  <path d="M14 100 C14 75 30 64 50 64 C70 64 86 75 86 100 Z" />
</svg>

<style>
  .silhouette { display: block; width: 100%; height: 100%; fill: currentColor; }
</style>
