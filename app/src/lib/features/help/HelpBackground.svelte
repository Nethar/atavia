<script lang="ts">
  // Na pozadí: klávesa F1 otevře nápovědu k aktuálnímu oknu; při spuštění tip dne.
  import { onMount } from "svelte";
  import type { BackgroundProps } from "../types";
  import { claimStart, startTaken } from "$lib/startWindow";
  import { reminderDue } from "../support/reminder";
  import { openHelp, shouldShowTipAtStart, skipTipToday } from "./help";
  import TipDialog from "./TipDialog.svelte";

  let _: BackgroundProps = $props();
  let showTip = $state(false);

  function onkeydown(e: KeyboardEvent) {
    if (e.key !== "F1") return;
    e.preventDefault();
    openHelp();
  }

  onMount(() => {
    // tip až po chvíli, aby nepřekážel otevírání rodokmenu
    const t = setTimeout(async () => {
      if (startTaken()) return skipTipToday(); // uvítání nebo novinky: tip až další den
      // Podpořte Atavii se ukáže za chvíli a má přednost
      if (document.querySelector("[aria-modal]") || reminderDue(Date.now(), false)) return;
      if ((await shouldShowTipAtStart()) && claimStart()) showTip = true;
    }, 800);
    return () => clearTimeout(t);
  });
</script>

<svelte:window {onkeydown} />

{#if showTip}
  <TipDialog onclose={() => (showTip = false)} />
{/if}
