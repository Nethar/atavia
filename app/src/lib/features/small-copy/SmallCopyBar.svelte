<script lang="ts">
  // Pruh nad otevřenou zmenšenou kopií: připomene, že fotky v plné velikosti jsou jinde.
  import { invoke } from "@tauri-apps/api/core";
  import { locale } from "$lib/i18n";
  import { tx } from "./texts";

  let { path }: { path: string | null } = $props();

  /** Kopie, u kterých uživatel pruh skryl (JSON, cesty k souborům). */
  const KEY = "small-copy-hidden";
  /** Kolik se jich pamatuje. */
  const KEEP = 50;

  let date = $state<string | null>(null);

  function hiddenFor(): string[] {
    try {
      const list = JSON.parse(localStorage.getItem(KEY) ?? "[]");
      return Array.isArray(list) ? list : [];
    } catch {
      return [];
    }
  }

  $effect(() => {
    const opened = path;
    date = null;
    if (!opened || hiddenFor().includes(opened)) return;
    invoke<string | null>("small_copy_date")
      .then((d) => path === opened && (date = d))
      .catch(() => {});
  });

  function hide() {
    if (path) localStorage.setItem(KEY, JSON.stringify([path, ...hiddenFor()].slice(0, KEEP)));
    date = null;
  }

  const day = (iso: string) => new Date(`${iso}T12:00`).toLocaleDateString(locale());
</script>

{#if date}
  <div class="small-copy-bar">
    <span>{tx().bar(day(date))}</span>
    <button onclick={hide}>{tx().hide}</button>
  </div>
{/if}

<style>
  .small-copy-bar {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    padding: 0.35rem 0.75rem;
    background: var(--panel);
    border-bottom: 1px solid var(--border);
  }
</style>
