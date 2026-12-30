<script lang="ts">
  // Běží na pozadí hlavního okna: po aktualizaci jednou ukáže velké novinky od předchozí verze.
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { claimStart } from "$lib/startWindow";
  import type { AppInfo } from "$lib/types";
  import type { BackgroundProps } from "../types";
  import { welcomeDue } from "../welcome/welcome";
  import { news } from "./items";
  import { newsSince, previousVersion, rememberVersion } from "./news";
  import WhatsNewDialog, { type ShownNews } from "./WhatsNewDialog.svelte";
  import { itemTexts } from "./texts";

  let _: BackgroundProps = $props();
  let shown = $state<ShownNews[]>([]);

  const images = import.meta.glob<string>("./img/*.webp", { eager: true, query: "?url", import: "default" });

  /** Načte obrázek předem, aby okno ani po listování chvíli neukazovalo prázdné místo. */
  const loaded: HTMLImageElement[] = [];
  function loadImage(n: ShownNews): Promise<void> {
    const image = new Image();
    image.src = n.image;
    loaded.push(image);
    return image.decode().catch(() => {});
  }

  onMount(() => {
    let timer: ReturnType<typeof setTimeout>;
    // hned, než si uvítání poznamená, že se ukázalo
    const firstRun = welcomeDue(false);
    const start = async () => {
      if (await invoke<boolean>("automated_test").catch(() => false)) return;
      const current = (await invoke<AppInfo>("app_info")).app_version;
      const items = newsSince(news, previousVersion(), current, firstRun);
      if (!items.length) rememberVersion(current);
      else if (claimStart()) {
        const ready = items.map((n) => ({ ...n, ...itemTexts()[n.id], image: images[`./img/${n.id}.webp`] }));
        await Promise.all(ready.map(loadImage));
        show(ready, current);
      }
    };
    const show = (items: ShownNews[], current: string) => {
      // nepřekážet jinému oknu (heslo k rodokmenu …): zkusit znovu za chvíli
      if (document.querySelector("[aria-modal]")) {
        timer = setTimeout(() => show(items, current), 5000);
        return;
      }
      rememberVersion(current);
      shown = items;
    };
    timer = setTimeout(() => start().catch(() => null), 300);

    // testy ovládání a snímky oken ke schválení si novinky pošlou samy
    const preview = async (e: Event) => {
      if (!(await invoke<boolean>("automated_test").catch(() => false))) return;
      const items = (e as CustomEvent<ShownNews[]>).detail;
      await Promise.all(items.map(loadImage));
      shown = items;
    };
    window.addEventListener("whats-new-preview", preview);
    return () => {
      clearTimeout(timer);
      window.removeEventListener("whats-new-preview", preview);
    };
  });
</script>

{#if shown.length}<WhatsNewDialog items={shown} onclose={() => (shown = [])} />{/if}
