<script lang="ts">
  // Běží na pozadí hlavního okna: jednou za čas samo nabídne okno Podpořte Atavii.
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import type { BackgroundProps } from "../types";
  import SupportDialog from "./SupportDialog.svelte";
  import { reminderDue } from "./reminder";

  let { app }: BackgroundProps = $props();
  let show = $state(false);

  onMount(() => {
    let timer: ReturnType<typeof setTimeout>;
    const check = async () => {
      const automated = await invoke<boolean>("automated_test").catch(() => false);
      if (!reminderDue(Date.now(), !automated)) return;
      // nepřekážet jinému oknu (Tip dne, heslo k rodokmenu …): zkusit znovu za chvíli
      if (document.querySelector("[aria-modal]")) timer = setTimeout(check, 30000);
      else show = true;
    };
    // až se program po spuštění usadí
    timer = setTimeout(check, 3000);

    // Minuty aktivní práce pro přehled v okně: okno je vpředu a do dvou minut se něco dělo.
    let lastInput = Date.now();
    const touch = () => (lastInput = Date.now());
    const events = ["pointerdown", "pointermove", "keydown", "wheel"] as const;
    for (const e of events) window.addEventListener(e, touch, { passive: true });
    const tick = setInterval(() => {
      if (document.hasFocus() && Date.now() - lastInput < 120000) {
        invoke("support_usage_tick").catch(() => {});
      }
    }, 60000);
    return () => {
      clearTimeout(timer);
      clearInterval(tick);
      for (const e of events) window.removeEventListener(e, touch);
    };
  });
</script>

{#if show}<SupportDialog {app} onclose={() => (show = false)} />{/if}
