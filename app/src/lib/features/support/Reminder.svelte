<script lang="ts">
  // Běží na pozadí hlavního okna: jednou za čas samo nabídne okno Podpořte Atavii.
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import type { BackgroundProps } from "../types";
  import { claimStart } from "$lib/startWindow";
  import SupportDialog from "./SupportDialog.svelte";
  import { reminderDue } from "./reminder";

  let { app }: BackgroundProps = $props();
  let show = $state(false);

  onMount(() => {
    let timer: ReturnType<typeof setTimeout>;
    let claimed = false;
    const check = async () => {
      const automated = await invoke<boolean>("automated_test").catch(() => false);
      if (!reminderDue(Date.now(), !automated)) return;
      // ukázalo se už jiné okno (uvítání, novinky): připomenout až při dalším spuštění
      if (!claimed && !claimStart()) return;
      claimed = true;
      // nepřekážet jinému oknu (Tip dne, heslo k rodokmenu …): zkusit znovu za chvíli
      if (document.querySelector("[aria-modal]")) timer = setTimeout(check, 30000);
      else show = true;
    };
    // až se program po spuštění usadí
    timer = setTimeout(check, 3000);

    // Dobu používání měří jádro programu i na pozadí; tady se mu jen občas ohlásí,
    // že se v okně pracuje (po hodině bez práce přestane počítat).
    const REPORT_EVERY = 5000;
    let reported = -REPORT_EVERY;
    const touch = () => {
      if (performance.now() - reported < REPORT_EVERY) return;
      reported = performance.now();
      invoke("support_active").catch(() => {});
    };
    const events = ["pointerdown", "keydown", "wheel"] as const;
    for (const e of events) window.addEventListener(e, touch, { passive: true, capture: true });
    return () => {
      clearTimeout(timer);
      for (const e of events) window.removeEventListener(e, touch, { capture: true });
    };
  });
</script>

{#if show}<SupportDialog {app} onclose={() => (show = false)} />{/if}
