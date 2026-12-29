<script lang="ts">
  // Běží na pozadí hlavního okna: při úplně prvním spuštění ukáže uvítání.
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import type { BackgroundProps } from "../types";
  import { claimStart } from "$lib/startWindow";
  import WelcomeDialog from "./WelcomeDialog.svelte";
  import { markWelcomeShown, welcomeDue } from "./welcome";

  let _: BackgroundProps = $props();
  let show = $state(false);

  onMount(() => {
    let timer: ReturnType<typeof setTimeout>;
    const check = async () => {
      const automated = await invoke<boolean>("automated_test").catch(() => false);
      if (!welcomeDue(automated)) return;
      claimStart();
      // nepřekážet jinému oknu (heslo k rodokmenu …): zkusit znovu za chvíli
      if (document.querySelector("[aria-modal]")) timer = setTimeout(check, 5000);
      else {
        markWelcomeShown();
        show = true;
      }
    };
    // dřív než Tip dne (ten se při otevřeném okně neukáže), ale až se okno vykreslí
    timer = setTimeout(check, 300);
    return () => clearTimeout(timer);
  });
</script>

{#if show}<WelcomeDialog onclose={() => (show = false)} />{/if}
