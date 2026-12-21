<script lang="ts">
  // „Moje stromy ▾“: ručně upravené stromy (uložená zobrazení) vedle druhů automatického stromu.
  // Vybráním se strom otevře k úpravám; v nabídce je i nový prázdný strom a správa toho otevřeného.
  import { invoke } from "@tauri-apps/api/core";
  import { t } from "$lib/i18n";
  import ContextMenu, { type MenuItem } from "$lib/ContextMenu.svelte";
  import type { ViewInfo } from "$lib/types";

  let {
    version = 0,
    current = null,
    onopen,
    onnew,
    extra = [],
    lead = [],
  }: {
    version?: number;
    /** Právě otevřený vlastní strom (null = automatický strom). */
    current?: number | null;
    onopen: (id: number) => void;
    onnew: () => void;
    /** Další položky (přejmenovat, kopie, smazat otevřeného stromu). */
    extra?: MenuItem[];
    /** Položky na začátku nabídky (Upravit rozložení zobrazeného stromu). */
    lead?: MenuItem[];
  } = $props();

  let views = $state<ViewInfo[]>([]);
  $effect(() => {
    void version;
    invoke<ViewInfo[]>("list_views")
      .then((list) => (views = list))
      .catch(() => (views = []));
  });

  let menu = $state<{ x: number; y: number } | null>(null);
  function open(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    menu = { x: r.left, y: r.bottom + 4 };
  }
  const name = $derived(views.find((v) => v.id === current)?.name ?? null);
  const items = $derived<MenuItem[]>([
    ...lead,
    ...views.map((v, i) => ({
      label: `${v.id === current ? "✓ " : ""}${v.name} (${v.people})`,
      action: () => onopen(v.id),
      ...(i === 0 && lead.length ? { separator: true } : {}),
    })),
    { label: t().views.newEmpty, action: onnew, separator: views.length > 0 || lead.length > 0 },
    ...extra,
  ]);
</script>

<button class="my-trees" class:on={current !== null} title={t().views.myTreesTitle} aria-haspopup="menu" onclick={open}>
  {name ?? t().views.myTrees}
</button>
{#if menu}<ContextMenu {...menu} {items} onclose={() => (menu = null)} />{/if}

<style>
  .my-trees { max-width: 13rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .my-trees::after { content: " ▾"; font-size: 0.8em; color: var(--muted); }
  .my-trees.on { border-color: var(--accent); color: var(--accent); }
</style>
