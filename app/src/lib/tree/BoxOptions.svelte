<script lang="ts">
  // Oddíl „Boxy“ v panelu Nastavení stromu: nejčastější volby vzhledu boxů rovnou u stromu.
  // Řádky boxu, znění popisku svatby a barvy generací jsou v okně Vzhled boxů (tlačítko dole).
  import { t } from "$lib/i18n";
  import { canonicalStyle, DEFAULT_BOX, normalizeStyle, weddingShown, type BoxStyle } from "$lib/boxStyle";
  import { setTreeStyle, treeStyle } from "./treeStyle.svelte";

  let {
    onmore,
    facts = false,
  }: {
    onmore: () => void;
    /** Strom ukazuje, co je doložené: box má pevné řádky, takže zbydou jen volby, které platí. */
    facts?: boolean;
  } = $props();

  const style = $derived(treeStyle());
  function change(patch: Partial<BoxStyle>) {
    setTreeStyle(canonicalStyle(normalizeStyle({ ...$state.snapshot(style), ...patch })));
  }
  const width = $derived(style.auto ? "auto" : style.wide ? "wide" : "normal");
  /** Věková hranice dětí zemřelých v útlém věku, když se volba zapne. */
  const YOUNG_AGE = 15;
  /** Vlastní popisek svatby, aby se po vypnutí a zapnutí vrátil. */
  let lastWedding: string[] | null = null;
  function setWedding(on: boolean) {
    if (!on) lastWedding = [...style.wedding];
    change({ wedding: on ? (lastWedding ?? [...DEFAULT_BOX.wedding]) : [] });
  }
  const plain = (s: string) => s.replace(/:\s*$/, "");
</script>

<label>{plain(t().boxStyle.width)}
  <select value={width} data-option="box-width" onchange={(e) => {
    const v = (e.currentTarget as HTMLSelectElement).value;
    change({ auto: v === "auto", wide: v === "wide" });
  }}>
    <option value="auto">{t().boxStyle.widthAuto}</option>
    <option value="normal">{t().boxStyle.widthNormal}</option>
    <option value="wide">{t().boxStyle.widthWide}</option>
  </select>
</label>
{#if !facts}
<label>{plain(t().boxStyle.portrait)}
  <select value={style.photo} data-option="box-photo" onchange={(e) => change({ photo: (e.currentTarget as HTMLSelectElement).value as BoxStyle["photo"] })}>
    <option value="color">{t().boxStyle.color}</option>
    <option value="gray">{t().boxStyle.gray}</option>
    <option value="none">{t().boxStyle.none}</option>
  </select>
</label>
<label class="check" title={t().boxStyle.weddingTitle}>
  <input type="checkbox" data-option="panel-wedding" checked={weddingShown(style)} onchange={(e) => setWedding((e.currentTarget as HTMLInputElement).checked)} />
  {t().boxStyle.wedding}
</label>
{/if}
<label class="check" title={t().boxStyle.altGenTitle}>
  <input type="checkbox" data-option="panel-alt-gen" checked={!!style.altGen} onchange={(e) => change({ altGen: (e.currentTarget as HTMLInputElement).checked })} />
  {t().boxStyle.altGen}
</label>
{#if !facts}
<label class="check" title={t().boxStyle.youngDeadTitle}>
  <input type="checkbox" data-option="panel-young-dead" checked={!!style.youngDead} onchange={(e) => change({ youngDead: (e.currentTarget as HTMLInputElement).checked ? YOUNG_AGE : undefined })} />
  {t().boxStyle.youngDead} {style.youngDead ?? YOUNG_AGE} {t().boxStyle.youngDeadAfter}
</label>
<button class="row-button" onclick={onmore} title={t().tree.boxStyleTitle}>{t().tree.boxStyle}</button>
{/if}
