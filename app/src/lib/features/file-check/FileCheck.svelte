<script lang="ts">
  // Po otevření rodokmenu zkontroluje soubor; najde-li něco nového, klidně to oznámí.
  import { untrack } from "svelte";
  import type { BackgroundProps } from "../types";
  import FileCheckDialog from "./FileCheckDialog.svelte";
  import { checkFile, clearCheck, fileCheck, firstTime } from "./state.svelte";

  let { app }: BackgroundProps = $props();
  const path = $derived(app.tree?.path ?? null);

  async function run(opened: string) {
    await checkFile();
    if (path === opened && fileCheck.report?.broken.length && firstTime(opened)) fileCheck.open = true;
  }

  $effect(() => {
    const opened = path;
    untrack(() => {
      clearCheck();
      if (opened) void run(opened);
    });
  });
</script>

{#if fileCheck.open && fileCheck.report && path}
  <FileCheckDialog {app} {path} report={fileCheck.report} onclose={() => (fileCheck.open = false)} />
{/if}
