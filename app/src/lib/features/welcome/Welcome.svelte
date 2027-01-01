<script lang="ts">
  // Běží na pozadí hlavního okna: při úplně prvním spuštění ukáže uvítání.
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import type { BackgroundProps } from "../types";
  import { claimStart } from "$lib/startWindow";
  import WelcomeDialog from "./WelcomeDialog.svelte";
  import { languageDue, markWelcomeShown, useSystemLanguage, welcomeDue } from "./welcome";

  let _: BackgroundProps = $props();
  let show = $state(false);
  let askLanguage = $state(false);

  onMount(() => {
    let timer: ReturnType<typeof setTimeout>;
    const check = () => {
      claimStart();
      // nepřekážet jinému oknu (heslo k rodokmenu …): zkusit znovu za chvíli
      if (document.querySelector("[aria-modal]")) timer = setTimeout(check, 5000);
      else show = true;
    };
    const start = async () => {
      // test uvítání si ho vyžádá, v ostatních testech ovládání se neukazuje
      const automated = (await invoke<boolean>("automated_test").catch(() => false)) && !sessionStorage.getItem("e2eWelcome");
      if (!welcomeDue(automated)) return;
      askLanguage = languageDue();
      // hned, ať se program neukáže česky a pak se nepřepne
      if (askLanguage) await useSystemLanguage();
      // dřív než Tip dne (ten se při otevřeném okně neukáže), ale až se okno vykreslí
      timer = setTimeout(check, 300);
    };
    void start();
    return () => clearTimeout(timer);
  });

  // bez potvrzeného jazyka se uvítání ukáže i příště
  function close() {
    markWelcomeShown();
    show = false;
  }
</script>

{#if show}<WelcomeDialog {askLanguage} onclose={close} />{/if}
