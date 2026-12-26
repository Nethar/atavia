<script lang="ts">
  // Otevře soubory předané běžícímu programu (při spuštění je vyzvedne hlavní okno).
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import type { BackgroundProps } from "../types";
  import { errorText } from "$lib/util";
  import { openPassed } from "./opening";

  let { app }: BackgroundProps = $props();

  const take = () => openPassed((path) => app.openFile(path)).catch((e) => app.error(errorText(e)));

  onMount(() => {
    const off = listen("open-files", take);
    // soubor předaný dřív, než okno začalo poslouchat
    off.then(take);
    return () => {
      off.then((f) => f());
    };
  });
</script>
