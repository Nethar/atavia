<script lang="ts">
  // Oddíl „Vzhled“ v panelu Nastavení stromu: písmo, šířka a barvy boxů. Změna je hned vidět ve stromu.
  import { untrack } from "svelte";
  import { t } from "$lib/i18n";
  import { ALT_DEFAULTS, type BoxStyle } from "$lib/boxStyle";
  import { TREE_FONTS, treeFont } from "$lib/features/tree-font/fonts.svelte";
  import { marks } from "$lib/features/marks/marks.svelte";
  import { tx as marksTx } from "$lib/features/marks/texts";
  import { plain } from "./plain";

  let {
    style,
    onchange,
    facts = false,
  }: {
    style: BoxStyle;
    /** Změna voleb vzhledu; live = přichází rychle po sobě (tažení v paletě barev, psaní věku). */
    onchange: (patch: Partial<BoxStyle>, live?: boolean) => void;
    /** Strom ukazuje, co je doložené: zemřelé děti se v něm neodlišují. */
    facts?: boolean;
  } = $props();

  const width = $derived(style.auto ? "auto" : style.wide ? "wide" : "normal");
  /** Věková hranice dětí zemřelých v útlém věku (pamatuje se i po vypnutí). */
  let lastAge = $state(untrack(() => style.youngDead) ?? 15);
  const youngAge = $derived(style.youngDead ?? lastAge);
  function setAge(value: string) {
    const n = Math.round(Number(value));
    if (!(n >= 1 && n <= 30)) return;
    lastAge = n;
    onchange({ youngDead: n }, true);
  }
  function setColor(i: number, value: string) {
    const c = [...(style.altColors ?? ALT_DEFAULTS)] as [string, string];
    c[i] = value;
    onchange({ altColors: c }, true);
  }
</script>

<label title={t().boxStyle.fontTitle}>{plain(t().boxStyle.font)}
  <select data-option="font" value={style.font ?? ""} onchange={(e) => onchange({ font: treeFont(e.currentTarget.value) })}>
    <option value="">{t().boxStyle.fonts.default}</option>
    {#each TREE_FONTS as f (f)}<option value={f}>{t().boxStyle.fonts[f]}</option>{/each}
  </select>
</label>
<label title={t().boxStyle.autoTitle}>{plain(t().boxStyle.width)}
  <select value={width} data-option="box-width" onchange={(e) => {
    const v = e.currentTarget.value;
    onchange({ auto: v === "auto", wide: v === "wide" });
  }}>
    <option value="auto">{t().boxStyle.widthAuto}</option>
    <option value="normal">{t().boxStyle.widthNormal}</option>
    <option value="wide">{t().boxStyle.widthWide}</option>
  </select>
</label>
<label class="check" title={marksTx().treeAncestorsTitle}>
  <input type="checkbox" data-option="panel-home-ancestors" checked={!!style.homeAncestors} onchange={(e) => onchange({ homeAncestors: e.currentTarget.checked })} />
  {marksTx().treeAncestors}
</label>
{#if style.homeAncestors && !marks.home}
  <p class="muted note" data-note="no-home">{marksTx().noHome}</p>
{/if}
<label class="check" title={t().boxStyle.altGenTitle}>
  <input type="checkbox" data-option="panel-alt-gen" checked={!!style.altGen} onchange={(e) => onchange({ altGen: e.currentTarget.checked })} />
  {t().boxStyle.altGen}
</label>
{#if style.altGen}
  <div class="colors">
    {#each [0, 1] as i (i)}
      {@const name = i === 0 ? t().boxStyle.altColorRoot : t().boxStyle.altColorNext}
      <input type="color" data-option="alt-color-{i}" value={style.altColors?.[i] ?? ALT_DEFAULTS[i]} title={name} aria-label={name} oninput={(e) => setColor(i, e.currentTarget.value)} />
    {/each}
    {#if style.altColors}
      <button data-option="alt-colors-reset" onclick={() => onchange({ altColors: undefined })}>{t().boxStyle.altColorsReset}</button>
    {/if}
  </div>
{/if}
{#if !facts}
  <div class="young" title={t().boxStyle.youngDeadTitle}>
    <label class="check">
      <input type="checkbox" data-option="panel-young-dead" checked={!!style.youngDead} onchange={(e) => onchange({ youngDead: e.currentTarget.checked ? youngAge : undefined })} />
      {t().boxStyle.youngDead}
    </label>
    <input type="number" min="1" max="30" value={youngAge} disabled={!style.youngDead} data-option="young-age"
      aria-label={`${t().boxStyle.youngDead} … ${t().boxStyle.youngDeadAfter}`} oninput={(e) => setAge(e.currentTarget.value)} />
    <span>{t().boxStyle.youngDeadAfter}</span>
  </div>
{/if}

<style>
  .note { margin: 0 0 0 1.4rem; font-size: 0.8rem; }
  .colors { display: flex; align-items: center; gap: 0.4rem; margin-left: 1.4rem; }
  .colors input { width: 2.2rem; height: 1.7rem; padding: 0.1rem; cursor: pointer; }
  .colors button { font-size: 0.8rem; padding: 0.15rem 0.45rem; }
  .young { display: flex; flex-wrap: wrap; align-items: center; gap: 0.2rem 0.35rem; padding-left: 1.4rem; font-size: 0.85rem; }
  /* zalomený konec popisku stojí pod textem, ne pod zaškrtávátkem */
  .young label { margin-left: -1.4rem; }
  .young input[type="number"] { width: 3.2rem; padding: 0.1rem 0.3rem; }
</style>
