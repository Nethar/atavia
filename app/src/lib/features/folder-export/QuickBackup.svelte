<script lang="ts">
  // Zkratka Zálohovat znovu (Ctrl+Shift+S, na Macu ji obsluhuje systémová lišta)
  // a okno, když složka není dostupná nebo má záloha co ohlásit.
  import { nativeShortcut } from "$lib/menu/nativeMenu";
  import type { BackgroundProps } from "../types";
  import { toBody } from "../sources/state.svelte";
  import { backup, backupNow, rememberedDir, treeKey } from "./backup.svelte";
  import FolderExport from "./FolderExport.svelte";

  let { app }: BackgroundProps = $props();

  $effect(() => {
    // složku zapíše každá povedená záloha, po jejím konci se zjistí znovu
    void backup.running;
    backup.repeatable = !!app.tree && !!rememberedDir(treeKey(app));
  });

  function onkeydown(e: KeyboardEvent) {
    if (!(e.ctrlKey || e.metaKey) || !e.shiftKey || e.altKey || e.key.toLowerCase() !== "s" || nativeShortcut(e)) return;
    e.preventDefault();
    if (!e.repeat) backupNow(app);
  }
</script>

<svelte:window {onkeydown} />

{#if backup.window && app.tree}
  <div use:toBody>
    <FolderExport {app} start={backup.window} onclose={() => (backup.window = null)} />
  </div>
{/if}
