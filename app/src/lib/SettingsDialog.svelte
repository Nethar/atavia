<script lang="ts">
  // Nastavení programu rozdělené do záložek (Vzhled, Jména a příjmení, Karta osoby,
  // Kontroly, Ostatní): jazyk, vlastní texty na klávesách F9–F12 a oddíly funkcí
  // (features/<funkce>/index.ts exportuje `settings` se záložkou `group`).
  import { onMount, untrack } from "svelte";
  import Modal from "./Modal.svelte";
  import { SNIPPET_KEYS, loadSnippets, saveSnippets } from "./snippets";
  import { countriesFor } from "./features/countries/state.svelte";
  import { settingsSections } from "./features/registry";
  import type { SettingsGroup } from "./features/types";
  import { LANGUAGES, language, preferredLanguage, setLanguage, t, type Lang } from "./i18n";

  /** `section`: oddíl, na kterém se okno otevře. */
  let { onclose, section }: { onclose: () => void; section?: string } = $props();
  let snippets = $state(loadSnippets());
  // Jako ostatní okna s úpravami se nastavení uloží při zavření okna (Zavřít, křížek,
  // Esc, klik mimo okno); jazyk se přepne hned.
  let lang = $state<Lang>(language());
  const savers: (() => void | Promise<void>)[] = [];

  const GROUPS: SettingsGroup[] = ["look", "names", "cardTree", "checks", "other"];
  // všechny oddíly zůstávají v okně (jen skryté), aby se při zavření uložily
  let current = $state<SettingsGroup>("look");
  const groupOf = (g: SettingsGroup | undefined): SettingsGroup => g ?? "other";
  untrack(() => {
    const at = section && settingsSections.find((s) => s.id === section);
    if (at) current = groupOf(at.group);
  });
  onMount(() => {
    if (section) document.querySelector(`[data-settings="${section}"]`)?.scrollIntoView({ block: "nearest" });
  });

  let closing = false;
  async function done() {
    if (closing) return;
    closing = true;
    try {
      saveSnippets($state.snapshot(snippets));
      for (const save of savers) await save();
      if (lang !== preferredLanguage()) {
        setLanguage(lang);
        countriesFor(lang);
      }
    } finally {
      onclose();
    }
  }

  function key(e: KeyboardEvent) {
    const i = GROUPS.indexOf(current);
    const next = e.key === "ArrowDown" ? i + 1 : e.key === "ArrowUp" ? i - 1 : -1;
    if (next < 0 || next >= GROUPS.length) return;
    e.preventDefault();
    current = GROUPS[next];
    document.getElementById(`settings-tab-${current}`)?.focus();
  }
</script>

<Modal title={t().settings.title} onclose={done} wide>
  <div class="layout">
    <div class="tabs" role="tablist" aria-orientation="vertical" aria-label={t().settings.groupsLabel} tabindex="-1" onkeydown={key}>
      {#each GROUPS as g (g)}
        <button
          id="settings-tab-{g}"
          role="tab"
          data-group={g}
          aria-selected={current === g}
          aria-controls="settings-panel-{g}"
          tabindex={current === g ? 0 : -1}
          onclick={() => (current = g)}
        >{t().settings.groups[g]}</button>
      {/each}
    </div>
    <div class="panels">
      {#each GROUPS as g (g)}
        <div id="settings-panel-{g}" role="tabpanel" aria-labelledby="settings-tab-{g}" hidden={current !== g}>
          {#if g === "look"}
            <h3><label for="settings-language">{t().settings.language}</label></h3>
            <select id="settings-language" bind:value={lang} onchange={() => setLanguage(lang, false)}>
              {#each LANGUAGES as l (l.code)}<option value={l.code}>{l.name}</option>{/each}
            </select>
            <p class="muted small">{t().settings.languageHint}</p>
          {/if}
          {#each settingsSections.filter((s) => groupOf(s.group) === g) as section (section.id)}
            <section class="feature-settings" data-settings={section.id}>
              <h3>{section.label}</h3>
              <section.component onsave={(save) => savers.push(save)} />
            </section>
          {/each}
          {#if g === "other"}
            <h3>{t().settings.snippetsTitle}</h3>
            <p class="muted small">{t().settings.snippetsHint}</p>
            <div class="grid">
              {#each SNIPPET_KEYS as key, i (key)}
                <label for="snippet-{key}"><kbd>{key}</kbd></label>
                <input id="snippet-{key}" bind:value={snippets[i]} placeholder={t().settings.notFilled} />
              {/each}
            </div>
          {/if}
        </div>
      {/each}
    </div>
  </div>
  {#snippet footer()}
    <button class="primary" onclick={done}>{t().common.close}</button>
  {/snippet}
</Modal>

<style>
  .layout { display: grid; grid-template-columns: 11rem minmax(0, 1fr); gap: 1.2rem; min-height: 22rem; }
  .tabs { display: flex; flex-direction: column; gap: 0.15rem; border-right: 1px solid var(--border); padding-right: 0.8rem; }
  .tabs button { text-align: left; border: none; background: none; padding: 0.45rem 0.6rem; border-radius: 0.4rem; color: var(--text); }
  .tabs button:hover { background: var(--hover); }
  .tabs button[aria-selected="true"] { background: var(--selected); color: var(--accent); font-weight: 600; }
  /* všechny záložky leží v jedné buňce, takže okno má velikost té největší a při přepínání neposkakuje;
     neaktivní zůstávají v rozvržení, jen nejsou vidět */
  .panels { min-width: 0; display: grid; grid-template-columns: minmax(0, 1fr); }
  .panels > [role="tabpanel"] { grid-area: 1 / 1; min-width: 0; }
  .panels > [role="tabpanel"][hidden] { display: block; visibility: hidden; }
  h3 { margin: 0 0 0.3rem; font-size: 1rem; }
  h3:not(:first-child), .feature-settings:not(:first-child) { margin-top: 1rem; }
  select { margin-bottom: 0.3rem; }
  .grid { display: grid; grid-template-columns: auto 1fr; gap: 0.4rem 0.6rem; align-items: center; margin-top: 0.6rem; }
  kbd { font-family: inherit; border: 1px solid var(--border); border-radius: 0.3rem; padding: 0.05rem 0.35rem; font-size: 0.85rem; }
  @media (max-width: 640px) {
    .layout { grid-template-columns: minmax(0, 1fr); }
    .tabs { flex-direction: row; flex-wrap: wrap; border-right: none; border-bottom: 1px solid var(--border); padding: 0 0 0.5rem; }
  }
</style>
