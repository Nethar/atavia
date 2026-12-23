<script lang="ts">
  // Na pozadí: po otevření rodokmenu a po každé úpravě načte středy portrétů
  // a dohledá obličeje v těch nových.
  import type { BackgroundProps } from "../types";
  import { clear, refresh, stop } from "./focus.svelte";

  let { app }: BackgroundProps = $props();
  const open = $derived(!!app.tree);
  const path = $derived(app.tree?.path);

  $effect(() => {
    void [app.version, path];
    if (!open) {
      clear();
      return;
    }
    // chvíli po úpravě, ať má přednost překreslení okna; bez zápisu (soubor jen pro čtení)
    // se středy jen neuloží
    const timer = setTimeout(() => refresh().catch(() => {}), 150);
    return () => {
      clearTimeout(timer);
      stop();
    };
  });
</script>
