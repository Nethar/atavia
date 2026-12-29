<script lang="ts">
  // Oddíl „Co je v boxech“ v panelu Nastavení stromu: šablona údajů, portrét a popisek svatby.
  // Vlastní řádky a znění popisku se skládají v okně Obsah boxů (tlačítko dole).
  import { t } from "$lib/i18n";
  import { DEFAULT_BOX, PRESETS, weddingShown, type BoxStyle } from "$lib/boxStyle";
  import { changeTreeStyle, treeStyle } from "$lib/tree/treeStyle.svelte";
  import { keepOwn, presetPatch, savedOwn, templateOf } from "./template";
  import { plain } from "./plain";
  import { tx } from "./texts";

  let { onedit }: { onedit: () => void } = $props();

  const style = $derived(treeStyle());
  const template = $derived(String(templateOf($state.snapshot(style.lines))));

  function pick(select: HTMLSelectElement) {
    const value = select.value;
    if (value !== "own") {
      keepOwn($state.snapshot(style.lines));
      changeTreeStyle(presetPatch(Number(value), style));
      return;
    }
    const lines = savedOwn();
    if (lines) changeTreeStyle({ lines });
    else {
      // vlastní řádky ještě nejsou: seznam zůstane na dosavadní šabloně, dokud v okně nevzniknou
      select.value = template;
      onedit();
    }
  }
  /** Vlastní popisek svatby, aby se po vypnutí a zapnutí vrátil. */
  let lastWedding: string[] | null = null;
  function setWedding(on: boolean) {
    if (!on) lastWedding = [...style.wedding];
    changeTreeStyle({ wedding: on ? (lastWedding ?? [...DEFAULT_BOX.wedding]) : [] });
  }
</script>

<label title={template === "own" ? tx().ownTitle : undefined}>{tx().content}
  <select value={template} data-option="content" onchange={(e) => pick(e.currentTarget)}>
    {#each PRESETS as p, i (i)}<option value={String(i)}>{p.label}</option>{/each}
    <option value="own">{tx().own}</option>
  </select>
</label>
<label>{plain(t().boxStyle.portrait)}
  <select value={style.photo} data-option="box-photo" onchange={(e) => changeTreeStyle({ photo: e.currentTarget.value as BoxStyle["photo"] })}>
    <option value="color">{t().boxStyle.color}</option>
    <option value="gray">{t().boxStyle.gray}</option>
    <option value="none">{t().boxStyle.none}</option>
  </select>
</label>
{#if style.photo !== "none"}
  <label class="check sub" title={t().boxStyle.portraitTopTitle}>
    <input type="checkbox" data-option="portrait-top" checked={!!style.portraitTop} onchange={(e) => changeTreeStyle({ portraitTop: e.currentTarget.checked })} />
    {tx().portraitTop}
  </label>
{/if}
<label class="check" title={t().boxStyle.weddingTitle}>
  <input type="checkbox" data-option="panel-wedding" checked={weddingShown(style)} onchange={(e) => setWedding(e.currentTarget.checked)} />
  {t().boxStyle.wedding}
</label>
<button class="row-button" data-edit-content onclick={onedit} title={tx().editTitle}>{tx().edit}</button>
