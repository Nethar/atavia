<script lang="ts">
  // Vyzvedne soubory předané programu a otevře první z nich.
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import type { BackgroundProps } from "../types";
  import { errorText } from "$lib/util";

  let { app }: BackgroundProps = $props();
  let busy = false;

  async function take() {
    if (busy) return;
    busy = true;
    try {
      const files = await invoke<string[]>("take_open_files");
      // otevřený může být jen jeden rodokmen: platí poslední předaný soubor
      const last = files.at(-1);
      if (last) await app.openFile(last);
    } catch (e: any) {
      app.error(errorText(e));
    } finally {
      busy = false;
    }
  }

  onMount(() => {
    take();
    const off = listen("open-files", take);
    return () => {
      off.then((f) => f());
    };
  });
</script>
