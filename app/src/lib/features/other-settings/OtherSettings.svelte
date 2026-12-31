<script lang="ts">
  // Oddíl okna Nastavení: jiná nastavení (poslední rodokmen po spuštění, osoba po otevření, řazení ID,
  // kontrola pravopisu, způsob vkládání souborů).
  import { prefs, savePrefs, type ShrinkMode } from "../media/api";
  import { untrack } from "svelte";
  import type { SettingsProps } from "../types";
  import { otherSettings, saveOtherSettings } from "./prefs.svelte";
  import { tx } from "./texts";
  import { openLastOnStart, setOpenLastOnStart } from "$lib/recent";
  import { t } from "$lib/i18n";

  let { onsave }: SettingsProps = $props();
  let idAlphabetical = $state(otherSettings().idAlphabetical);
  let openOnHome = $state(otherSettings().openOnHome);
  let spellcheck = $state(otherSettings().spellcheck);
  let link = $state(prefs().link ? "link" : "embed");
  let shrink = $state<ShrinkMode>(prefs().large);
  let openLast = $state(openLastOnStart());

  untrack(() => onsave)(() => {
    saveOtherSettings({ idAlphabetical, openOnHome, spellcheck });
    savePrefs({ link: link === "link", large: shrink });
    setOpenLastOnStart(openLast);
  });
</script>

<!-- stejná volba je na úvodní obrazovce pod seznamem naposledy otevřených -->
<label class="check">
  <input id="other-open-last" type="checkbox" bind:checked={openLast} />
  {t().start.openLast}
</label>
<label class="check">
  <input id="other-open-on-home" type="checkbox" bind:checked={openOnHome} />
  {tx().openOnHome}
</label>
<label class="check">
  <input id="other-id-alphabetical" type="checkbox" bind:checked={idAlphabetical} />
  {tx().idAlphabetical}
</label>
<label class="check">
  <input id="other-spellcheck" type="checkbox" bind:checked={spellcheck} />
  {tx().spellcheck}
</label>
<label class="row" for="other-media-link">
  {tx().mediaLink}
  <select id="other-media-link" bind:value={link}>
    <option value="embed">{tx().mediaEmbedOption}</option>
    <option value="link">{tx().mediaLinkOption}</option>
  </select>
</label>
<p class="muted small">{tx().mediaHint}</p>
<label class="row" for="other-media-shrink">
  {tx().shrink}
  <select id="other-media-shrink" bind:value={shrink}>
    <option value="ask">{tx().shrinkAsk}</option>
    <option value="always">{tx().shrinkAlways}</option>
    <option value="never">{tx().shrinkNever}</option>
  </select>
</label>

<style>
  .check { display: flex; gap: 0.4rem; align-items: center; margin: 0.25rem 0; }
  .row { display: flex; gap: 0.6rem; align-items: center; margin: 0.5rem 0 0.2rem; flex-wrap: wrap; }
</style>
