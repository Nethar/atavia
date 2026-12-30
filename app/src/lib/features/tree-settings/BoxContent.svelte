<script lang="ts">
  // Oddíl „Co je v boxech“ v panelu Nastavení stromu: šablona údajů, portrét a popisek svatby.
  // Vlastní řádky a znění popisku se skládají v okně Obsah boxů (tlačítko dole).
  import { t } from "$lib/i18n";
  import { DEFAULT_BOX, PRESETS, shapeOfPortrait, weddingShown, type BoxStyle } from "$lib/boxStyle";
    import { keepOwn, presetPatch, savedOwn, templateOf, type OwnStore } from "./template";
  import { plain } from "./plain";
  import { tx } from "./texts";

  let {
    style,
    onchange,
    onedit,
    store = "default",
  }: {
    /** Vzhled, který panel mění: výchozí pro automatické stromy, nebo vlastní uloženého stromu. */
    style: BoxStyle;
    onchange: (patch: Partial<BoxStyle>) => void;
    onedit: () => void;
    store?: OwnStore;
  } = $props();

  const template = $derived(String(templateOf($state.snapshot(style.lines))));

  function pick(select: HTMLSelectElement) {
    const value = select.value;
    if (value !== "own") {
      keepOwn($state.snapshot(style.lines), store);
      onchange(presetPatch(Number(value), style));
      return;
    }
    const lines = savedOwn(store);
    if (lines) onchange({ lines });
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
    onchange({ wedding: on ? (lastWedding ?? [...DEFAULT_BOX.wedding]) : [] });
  }
</script>

<label title={template === "own" ? tx().ownTitle : undefined}>{tx().content}
  <select value={template} data-option="content" onchange={(e) => pick(e.currentTarget)}>
    {#each PRESETS as p, i (i)}<option value={String(i)}>{p.label}</option>{/each}
    <option value="own">{tx().own}</option>
  </select>
</label>
<label>{plain(t().boxStyle.portrait)}
  <select value={style.photo} data-option="box-photo" onchange={(e) => onchange({ photo: e.currentTarget.value as BoxStyle["photo"] })}>
    <option value="color">{t().boxStyle.color}</option>
    <option value="gray">{t().boxStyle.gray}</option>
    <option value="none">{t().boxStyle.none}</option>
  </select>
</label>
{#if style.photo !== "none"}
  <label class="check sub" title={t().boxStyle.portraitTopTitle}>
    <input type="checkbox" data-option="portrait-top" checked={!!style.portraitTop} onchange={(e) => onchange({ portraitTop: e.currentTarget.checked })} />
    {tx().portraitTop}
  </label>
  <!-- nevybraný tvar se řídí umístěním; výběr platí pro obě umístění -->
  <label title={tx().portraitShapeTitle}>{tx().portraitShape}
    <select value={shapeOfPortrait(style)} data-option="portrait-shape" onchange={(e) => onchange({ portraitShape: e.currentTarget.value as BoxStyle["portraitShape"] })}>
      <option value="round">{tx().round}</option>
      <option value="square">{tx().square}</option>
    </select>
  </label>
{/if}
<label class="check" title={t().boxStyle.weddingTitle}>
  <input type="checkbox" data-option="panel-wedding" checked={weddingShown(style)} onchange={(e) => setWedding(e.currentTarget.checked)} />
  {t().boxStyle.wedding}
</label>
<button class="row-button" data-edit-content onclick={onedit} title={tx().editTitle}>{tx().edit}</button>
