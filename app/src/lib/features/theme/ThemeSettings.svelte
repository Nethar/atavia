<script lang="ts">
  import { withKeys } from "$lib/keys";
  // Oddíl okna Nastavení: výběr motivu. Kliknutí motiv hned ukáže,
  // uloží se při zavření okna Nastavení.
  import { onDestroy, untrack } from "svelte";
  import type { SettingsProps } from "../types";
  import { THEMES, applyTheme, savedTheme, saveTheme, type Theme } from "./theme";
  import { tx } from "./texts";
  import { nameMode, setBirthSurnameMode } from "$lib/nameDisplay.svelte";
  import { FONT_LEVELS, applyFontLevel, font, saveFontLevel, savedFontLevel, type FontLevel } from "./fontSize.svelte";
  import { applyCompact, density, saveCompact, savedCompact } from "./density.svelte";

  let { onsave }: SettingsProps = $props();
  const original = savedTheme();
  let theme = $state<Theme>(original);
  let saved = false;
  const originalFont = savedFontLevel();
  let fontLevel = $state<FontLevel>(font.level);
  const originalCompact = savedCompact();
  let compact = $state(density.compact);

  untrack(() => onsave)(() => {
    saved = true;
    saveTheme(theme);
    saveFontLevel(fontLevel);
    saveCompact(compact);
  });
  onDestroy(() => {
    if (!saved) {
      applyTheme(original);
      applyFontLevel(originalFont);
      applyCompact(originalCompact);
    }
  });

  function pickFont(l: FontLevel) {
    fontLevel = l;
    applyFontLevel(l);
  }

  function pick(t: Theme) {
    theme = t;
    applyTheme(t);
  }
</script>

<div class="themes" role="radiogroup" aria-label={tx().title}>
  {#each THEMES as th (th)}
    <button
      type="button"
      role="radio"
      aria-checked={theme === th}
      class="theme"
      class:on={theme === th}
      data-theme-option={th}
      data-theme-preview={th}
      onclick={() => pick(th)}
    >
      <span class="sample" aria-hidden="true">
        <span class="bar"></span>
        <span class="box"><span class="name">{tx().sample}</span><span class="line"></span></span>
      </span>
      <span class="label">{tx().names[th]}</span>
      <span class="hint">{tx().hints[th]}</span>
    </button>
  {/each}
</div>
<p class="muted small">{tx().darkHint}</p>

<h4 class="fs-title">{tx().fontSize}</h4>
<div class="sizes" role="radiogroup" aria-label={tx().fontSize}>
  {#each FONT_LEVELS as _, l (l)}
    <button type="button" role="radio" aria-checked={fontLevel === l} class="size" class:on={fontLevel === l} data-font-option={l} onclick={() => pickFont(l as FontLevel)}>
      {tx().fontNames[l]} <span class="muted small">{Math.round(FONT_LEVELS[l] * 100)} %</span>
    </button>
  {/each}
</div>
<p class="muted small">{withKeys(tx().fontHint)}</p>

<h4 class="fs-title">{tx().densityTitle}</h4>
<div class="sizes" role="radiogroup" aria-label={tx().densityTitle}>
  <button type="button" role="radio" aria-checked={!compact} class="size" class:on={!compact} data-density-option="normal" onclick={() => ((compact = false), applyCompact(false))}>{tx().densityNormal}</button>
  <button type="button" role="radio" aria-checked={compact} class="size" class:on={compact} data-density-option="compact" onclick={() => ((compact = true), applyCompact(true))}>{tx().densityCompact}</button>
</div>
<p class="muted small">{tx().densityHint}</p>

<h4 class="fs-title">{tx().namesTitle}</h4>
<div class="sizes" role="radiogroup" aria-label={tx().namesTitle}>
  <button type="button" role="radio" aria-checked={!nameMode.birth} class="size" class:on={!nameMode.birth} data-name-mode="married" onclick={() => setBirthSurnameMode(false)}>{tx().namesMarried}</button>
  <button type="button" role="radio" aria-checked={nameMode.birth} class="size" class:on={nameMode.birth} data-name-mode="birth" onclick={() => setBirthSurnameMode(true)}>{tx().namesBirth}</button>
</div>
<p class="muted small">{tx().namesHint}</p>

<style>
  .fs-title { margin: 0.9rem 0 0.3rem; }
  .sizes { display: flex; gap: 0.5rem; flex-wrap: wrap; margin: 0.3rem 0; }
  .size { padding: 0.4rem 0.8rem; border: var(--line) solid var(--border); border-radius: var(--radius-lg); background: var(--panel); color: var(--ink); }
  .size.on { border-color: var(--accent); box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 35%, transparent); }
  .themes { display: grid; grid-template-columns: repeat(auto-fit, minmax(9.5rem, 1fr)); gap: 0.5rem; margin: 0.3rem 0; }
  /* Každá volba je celá ve svém motivu (data-theme-preview, viz theme.css),
     takže vypadá stejně, ať je v okně zapnutý kterýkoli motiv. */
  .theme {
    display: flex; flex-direction: column; align-items: stretch; gap: 0.3rem; text-align: left;
    padding: 0.5rem; border: var(--line) solid var(--border); border-radius: var(--radius-lg);
    background: var(--panel); color: var(--ink); font-family: var(--font); font-size: var(--font-size);
  }
  .theme:hover { background: var(--panel); border-color: var(--border-strong); }
  .theme.on { border-color: var(--accent); box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 35%, transparent); }
  .label { font-weight: 600; }
  .hint { font-size: 0.85em; color: var(--muted); }
  .muted { color: var(--muted); }
  .small { font-size: 0.85rem; }
  /* malý náhled motivu: lišta a box osoby v jeho barvách a písmu */
  .sample {
    display: block; height: 3.6rem; border-radius: var(--radius); overflow: hidden; position: relative;
    border: var(--line) solid var(--border); background: var(--bg);
  }
  .bar { display: block; height: 0.9rem; background: var(--header-bg); border-bottom: var(--line) solid var(--border); }
  .box {
    position: absolute; left: 0.6rem; right: 0.6rem; top: 1.4rem; padding: 0.25rem 0.4rem; display: flex; flex-direction: column; gap: 0.2rem;
    background: var(--panel); color: var(--ink); border: var(--line) solid var(--border);
    border-left: calc(3 * var(--line)) solid var(--male); border-radius: var(--radius-chip);
    box-shadow: var(--tree-shadow);
  }
  .name { font-family: var(--font-name); font-size: 0.85em; font-weight: 600; line-height: 1; }
  .line { display: block; height: 0.3rem; width: 60%; border-radius: 2px; background: var(--border); }
</style>
