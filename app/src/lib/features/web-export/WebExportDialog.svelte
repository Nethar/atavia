<script lang="ts">
  import { shownSurname } from "$lib/nameDisplay.svelte";
  import { t } from "$lib/i18n";
  import { tx } from "./texts";
  // Export rodokmenu jako webové stránky (náhrada programu Ancestry2HTML).
  // Nastavení se pamatuje pro každý rodokmen zvlášť.
  import { untrack } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { open, save } from "$lib/fileDialog";
  import Modal from "$lib/Modal.svelte";
  import WorkWindow from "$lib/WorkWindow.svelte";
  import { Work, type Track } from "$lib/work.svelte";
  import PersonPicker from "$lib/PersonPicker.svelte";
  import type { FeatureProps } from "../types";
  import GroupFilter from "./GroupFilter.svelte";
  import { errorText } from "$lib/util";
  import { sizeLabel } from "../media/api";
  import { chooseScope } from "$lib/scopeQuestion.svelte";
  import {
    emptySelection, loadSettings, newSalt, roughly, safeFileName, saveSettings,
    type Hide, type SaveStep, type SaveTarget, type Scope, type SingleSize, type SiteOptions, type SiteSummary, type WebExportChoices, type WebExportResult,
  } from "./types";

  let { app, onclose }: FeatureProps = $props();

  // nastavení se načte jednou při otevření okna (podle rodokmenu a vybrané osoby v tu chvíli)
  const start = untrack(() => ({
    key: `atavia.webExport.${app.tree?.path ?? app.tree?.name ?? ""}`,
    name: app.tree?.name ?? "",
    selected: app.selected,
    ids: new Set(app.people.map((p) => p.id)),
  }));
  const KEY = start.key;
  const defaults: SiteOptions = {
    title: tx().defaultTitle(start.name),
    intro: "",
    author: "",
    theme: "classic",
    selection: emptySelection(),
    privacy: { rules: [], omit_living: false },
    assume_dead_after_100: true,
    main_person: start.selected,
    scope: "everyone",
    maps: "mapy_cz",
    sections: { hierarchy: true, table: true, places: true, map: true, statistics: true, photos: true, documents: true, files: true, tree: true },
    person_tree: true,
    source_scans: false,
    source_list: false,
    birth_surnames: false,
    places_towns: false,
  };
  const options = $state<SiteOptions>(loadSettings(KEY, defaults));
  if (options.main_person !== null && !start.ids.has(options.main_person)) {
    options.main_person = start.selected;
  }

  // Zaheslovaný web. Heslo se neukládá; sůl ano, aby se stejným heslem zůstal i nově nahraný web
  // otevřený těm, kdo si heslo nechali zapamatovat.
  const LOCK_KEY = `atavia.webLock.${start.key.slice("atavia.webExport.".length)}`;
  const MIN_PASSWORD = 8;
  const lock = $state(loadSettings(LOCK_KEY, { on: false, salt: newSalt(), named: false, name: "" }));
  let password = $state("");
  const passwordShort = $derived(password.trim().replace(/\s+/g, " ").length < MIN_PASSWORD);
  let passwordInput = $state<HTMLInputElement>();

  /** Heslo pro uložení (null = web bez hesla); chybí-li, ukáže políčko a vrátí false. */
  function protection(): { password: string; salt: string; public_name: string } | null | false {
    if (!lock.on) return null;
    if (!passwordShort) return { password, salt: lock.salt, public_name: lock.named ? lock.name.trim() || options.title.trim() : "" };
    tab = "privacy";
    error = tx().passwordShort;
    setTimeout(() => passwordInput?.focus());
    return false;
  }

  let choices = $state<WebExportChoices | null>(null);
  let summary = $state<SiteSummary | null>(null);
  let error = $state("");
  const work = new Work<SaveStep>("media");
  let previewing = $state(false);
  let done = $state<WebExportResult | null>(null);
  let pickMain = $state(false);

  invoke<WebExportChoices>("web_export_choices").then((c) => {
    choices = c;
    // bez uloženého nastavení: profil „pro známé“ (skryté kontakty)
    if (!options.privacy.rules.length) options.privacy = structuredClone(c.profiles[1].privacy);
  });

  /** Který profil odpovídá pravidlům (null = vlastní nastavení). */
  const profile = $derived.by(() => {
    if (!choices) return null;
    const rule = (f: string, p = options.privacy) => p.rules.find((r) => r.field === f)?.hide ?? "never";
    return choices.profiles.find((p) => choices!.fields.every((f) => rule(f.id) === rule(f.id, p.privacy)))?.id ?? null;
  });

  function setProfile(id: string) {
    const p = choices?.profiles.find((x) => x.id === id);
    if (p) options.privacy = { ...$state.snapshot(p.privacy), omit_living: options.privacy.omit_living };
  }

  function hideOf(field: string): Hide {
    return options.privacy.rules.find((r) => r.field === field)?.hide ?? "never";
  }
  function setHide(field: string, hide: Hide) {
    options.privacy.rules = [...options.privacy.rules.filter((r) => r.field !== field), { field, hide }];
  }

  const mainName = $derived.by(() => {
    const p = app.people.find((x) => x.id === options.main_person);
    return p ? [p.given, shownSurname(p)].filter(Boolean).join(" ") || t().common.noName : "";
  });

  // souhrn se obnoví po každé změně nastavení
  $effect(() => {
    const o = $state.snapshot(options);
    void app.version;
    const t = setTimeout(() => {
      invoke<SiteSummary>("web_export_summary", { options: o })
        .then((s) => (summary = s))
        .catch((e) => (error = errorText(e)));
    }, 250);
    return () => clearTimeout(t);
  });

  // Odhad velikosti jednoho souboru sestaví stránky doopravdy, u velkého rodokmenu to chvíli trvá:
  // počítá se vždy jen jeden a po dalších změnách až ten poslední. Do té doby zůstane minulý.
  let size = $state<SingleSize | null>(null);
  let measuring = false;
  let waiting: SiteOptions | null = null;
  let closed = false;
  async function measure(o: SiteOptions) {
    waiting = o;
    if (measuring) return;
    measuring = true;
    while (waiting && !closed) {
      const next: SiteOptions = waiting;
      waiting = null;
      // odhad je jen navíc, bez něj se web uloží také
      const result = await invoke<SingleSize>("web_export_size", { options: next }).catch(() => null);
      if (!waiting) size = result;
    }
    measuring = false;
  }
  $effect(() => {
    const o = $state.snapshot(options);
    void app.version;
    const t = setTimeout(() => measure(o), 600);
    return () => clearTimeout(t);
  });
  $effect(() => () => { closed = true; });

  /** Karta okna (pamatuje se). */
  let tab = $state<"content" | "privacy" | "look">((localStorage.getItem("webExportTab") as "content") ?? "content");
  $effect(() => localStorage.setItem("webExportTab", tab));

  /** Úvodní stránka webu pro náhledy motivů; tvoří se, jen když je karta Vzhled vidět. */
  let home = $state("");
  /** Motiv se do náhledu dosazuje až tady, jeho změna proto stránku znovu netvoří. */
  const homeOptions = $derived(JSON.stringify({ ...options, theme: "classic" }));
  $effect(() => {
    if (tab !== "look") return;
    const o = JSON.parse(homeOptions);
    void app.version;
    let current = true;
    invoke<string>("web_export_home", { options: o })
      .then((html) => current && (home = html))
      .catch((e) => (error = errorText(e)));
    return () => (current = false);
  });
  const homeIn = (theme: string) => home.replace('data-theme="classic"', `data-theme="${theme}"`);

  /** Pustí ukládání s ukazatelem; `f` dostane, co příkaz k hlášení postupu potřebuje. */
  async function run(f: (track: Track<SaveStep>) => Promise<void>, forPreview = false) {
    error = "";
    previewing = forPreview;
    try {
      await work.run(f);
      saveSettings(KEY, $state.snapshot(options));
      saveSettings(LOCK_KEY, $state.snapshot(lock));
    } catch (e: any) {
      error = errorText(e);
    }
  }

  const preview = () => run((track) => invoke("web_export_preview", { options: $state.snapshot(options), ...track }), true);

  /** Vybraná složka, nebo její nová podsložka, když jsou ve vybrané cizí soubory; null = zrušeno. */
  async function safeFolder(path: string): Promise<string | null> {
    error = "";
    try {
      const target = await invoke<SaveTarget>("web_export_target", { path });
      if (!target.ask) return path;
      const name = target.subfolder.split(/[\\/]/).pop()!;
      const shown = target.overwrites.slice(0, 5).join(", ") + (target.overwrites.length > 5 ? "…" : "");
      const choice = await chooseScope({
        title: tx().foreignTitle,
        text: shown ? tx().foreignOverwrite(shown) : tx().foreignText,
        options: [{ label: tx().intoSubfolder(name), primary: true }, { label: tx().intoFolder }],
      });
      return choice === null ? null : choice === 0 ? target.subfolder : path;
    } catch (e: any) {
      error = errorText(e);
      return null;
    }
  }

  const toFolder = async () => {
    const lockWith = protection();
    if (lockWith === false) return;
    // Testy ovládání podstrčí složku, nativní okno výběru se v nich ovládat nedá.
    const hook = window as unknown as { __webFolder?: string };
    const picked = hook.__webFolder ?? await open({ directory: true, title: tx().folderDialog });
    if (typeof picked !== "string") return;
    const path = await safeFolder(picked);
    if (!path) return;
    await run(async (track) => {
      done = await invoke<WebExportResult | null>("web_export_save", { options: $state.snapshot(options), path, zip: false, protection: lockWith, ...track });
    });
  };

  const toZip = async () => {
    const lockWith = protection();
    if (lockWith === false) return;
    const path = await save({
      defaultPath: `${safeFileName(app.tree?.name ?? "", "web")}-web.zip`,
      filters: [{ name: tx().zipFilter, extensions: ["zip"] }],
    });
    if (!path) return;
    await run(async (track) => {
      done = await invoke<WebExportResult | null>("web_export_save", { options: $state.snapshot(options), path, zip: true, protection: lockWith, ...track });
    });
  };

  /** Jeden soubor HTML k poslání (obrázky uvnitř, bez mapy). */
  let mobile = $state(false);
  const toMobile = async () => {
    const lockWith = protection();
    if (lockWith === false) return;
    // Testy ovládání podstrčí cestu, nativní okno uložení se v nich ovládat nedá.
    const hook = window as unknown as { __webSave?: string };
    const path = hook.__webSave ?? await save({
      // název zaheslovaného souboru neprozradí jméno rodu
      defaultPath: `${lockWith ? "web" : safeFileName(app.tree?.name ?? "", "web")}-mobil.html`,
      filters: [{ name: tx().mobileFilter, extensions: ["html"] }],
    });
    if (!path) return;
    await run(async (track) => {
      done = await invoke<WebExportResult | null>("web_export_save", {
        options: $state.snapshot(options), path, zip: false, single: true, protection: lockWith, ...track,
      });
      mobile = !!done;
    });
  };

  /** Nabídka tlačítka Uložit…: do složky, ZIP, jeden soubor. */
  let saveMenu = $state(false);
  const saveItems = () => [
    { label: tx().saveFolder, action: toFolder },
    { label: tx().saveZip, action: toZip },
    { label: tx().saveMobile, action: toMobile, title: tx().mobileTitle },
  ];

  const SCOPES: Scope[] = ["everyone", "ancestors", "family"];
  const SECTIONS: (keyof SiteOptions["sections"])[] = [
    "hierarchy", "table", "tree", "places", "map", "statistics", "photos", "documents", "files",
  ];
</script>

<svelte:window onpointerdown={(e) => saveMenu && !(e.target as Element).closest?.(".save") && (saveMenu = false)} />

<!-- během ukládání okno nereaguje, postup je v okně nad ním -->
<div class="under" inert={!!work.progress}>
<Modal title={tx().title} {onclose} wide>
  {#if done}
    <div class="done">
      <p><strong>{tx().saved}</strong> {tx().contains(done.people, done.portraits, done.media)}</p>
      {#if lock.on}
        <p class="note">{mobile ? tx().protectedMobileNote : tx().protectedNote}</p>
      {:else if mobile}
        <p class="note">{tx().mobileNote}</p>
      {:else if done.index}
        <p class="note">{tx().folderNote}</p>
      {:else}
        <p class="note">{tx().zipNote}</p>
      {/if}
    </div>
  {:else}
    <div class="tabs" role="tablist">
      <button role="tab" class:active={tab === "content"} onclick={() => (tab = "content")}>{tx().tabContent}</button>
      <button role="tab" class:active={tab === "privacy"} onclick={() => (tab = "privacy")}>{tx().tabPrivacy}</button>
      <button role="tab" class:active={tab === "look"} onclick={() => (tab = "look")}>{tx().tabLook}</button>
    </div>
    <!-- karty stojí v jedné buňce mřížky, aby okno při přepínání neměnilo velikost -->
    <div class="panes">
      <div class="pane" class:hidden={tab !== "content"}>
        <div class="layout">
          <div class="col">
            <label>{tx().heading} <input bind:value={options.title} /></label>
            <label>{tx().intro} <textarea rows="3" bind:value={options.intro} placeholder={tx().introPlaceholder}></textarea></label>
            <label>{tx().author} <input bind:value={options.author} placeholder={tx().optional} /></label>
            <div class="main-person">
              <span class="lbl">{tx().mainPerson}</span>
              <span>{mainName || tx().notChosen}</span>
              <button class="link" onclick={() => (pickMain = !pickMain)}>{pickMain ? tx().done : tx().change}</button>
              {#if options.main_person !== null}<button class="link" onclick={() => (options.main_person = null)}>{tx().clear}</button>{/if}
            </div>
            {#if pickMain}<PersonPicker people={app.people} bind:selected={options.main_person} onpick={() => (pickMain = false)} />{/if}
            <p class="hint">{tx().mainHint}</p>
            <!-- bez hlavní osoby není podle koho vybírat, platí všichni -->
            <label>{tx().scope}
              <select data-option="scope" disabled={options.main_person === null}
                bind:value={() => (options.main_person === null ? "everyone" : options.scope), (v) => (options.scope = v)}>
                {#each SCOPES as s (s)}<option value={s}>{tx().scopes[s]}</option>{/each}
              </select>
            </label>
            {#if options.main_person !== null && options.scope !== "everyone"}<p class="hint">{tx().scopeHints[options.scope]}</p>{/if}
          </div>
          <div class="col">
            <fieldset>
              <legend>{tx().parts}</legend>
              {#each SECTIONS as key (key)}
                <label class="check"><input type="checkbox" bind:checked={options.sections[key]} /> {tx().sections[key]}</label>
              {/each}
              <label class="check"><input type="checkbox" bind:checked={options.person_tree} /> {tx().personTree}</label>
              <label class="check" title={tx().scansTitle}><input type="checkbox" bind:checked={options.source_scans} data-option="scans" /> {tx().scans}</label>
              {#if options.source_scans && summary?.scans === 0}
                <p class="hint scans-hint">{tx().scansNone}</p>
              {:else if options.source_scans && !lock.on}
                <p class="hint scans-hint">{tx().scansPublic}</p>
              {/if}
              <label class="check" title={tx().sourceListTitle}><input type="checkbox" bind:checked={options.source_list} data-option="source-list" /> {tx().sourceList}</label>
              {#if options.source_list && summary?.sourced === 0}
                <p class="hint">{tx().sourceListNone}</p>
              {/if}
              <label class="check"><input type="checkbox" bind:checked={options.birth_surnames} /> {tx().birthSurnames}</label>
              <label class="row-select" title={tx().placesModeTitle}>{tx().placesMode}
                <select bind:value={options.places_towns} data-option="places-towns" disabled={!options.sections.places}>
                  <option value={false}>{tx().placesFull}</option>
                  <option value={true}>{tx().placesTowns}</option>
                </select>
              </label>
            </fieldset>
            <GroupFilter bind:selection={options.selection} />
          </div>
        </div>
      </div>

      <!-- vlevo volby i heslo, vpravo tabulka: co profil zobrazí, je vidět hned a bez posouvání -->
      <div class="pane layout privacy" class:hidden={tab !== "privacy"}>
        <div class="col">
          <label class="profile">{tx().profile}
            <select value={profile ?? ""} onchange={(e) => setProfile(e.currentTarget.value)}>
              {#each choices?.profiles ?? [] as p (p.id)}<option value={p.id}>{p.label}</option>{/each}
              {#if profile === null}<option value="">{tx().custom}</option>{/if}
            </select>
          </label>
          <label class="check"><input type="checkbox" bind:checked={options.privacy.omit_living} /> {tx().omitLiving}</label>
          <label class="check"><input type="checkbox" bind:checked={options.assume_dead_after_100} /> {tx().deadAfter100}</label>
          <label class="check" title={tx().protectTitle}><input type="checkbox" bind:checked={lock.on} data-option="protect" /> {tx().protect}</label>
          {#if lock.on}
            <div class="protect">
              <label>{tx().webPassword}
                <input name="web-password" bind:this={passwordInput} bind:value={password} autocomplete="off" autocapitalize="none" spellcheck="false" oninput={() => (error = "")} />
              </label>
              <p class="hint">{tx().passwordHint}</p>
              <p class="hint">{tx().passwordNote}</p>
              <label class="check"><input type="checkbox" bind:checked={lock.named} data-option="public-name" /> {tx().publicName}</label>
              {#if lock.named}
                <!-- prázdné políčko = nadpis webu -->
                <input name="public-name" aria-label={tx().publicName} bind:value={lock.name} placeholder={options.title} />
              {/if}
              <p class="hint">{tx().publicNameHint}</p>
            </div>
          {/if}
        </div>
        <table>
          <thead><tr><th>{tx().showField}</th><th>{tx().show.never}</th><th>{tx().show.living}</th><th>{tx().show.always}</th></tr></thead>
          <tbody>
            {#each choices?.fields ?? [] as f (f.id)}
              <tr>
                <td>{f.label}</td>
                {#each ["never", "living", "always"] as const as h (h)}
                  <td><input type="radio" name={`hide-${f.id}`} aria-label={`${f.label}: ${tx().show[h]}`} checked={hideOf(f.id) === h} onchange={() => setHide(f.id, h)} /></td>
                {/each}
              </tr>
            {/each}
          </tbody>
        </table>
      </div>

      <div class="pane look" class:hidden={tab !== "look"}>
        <!-- každá karta je zmenšená skutečná úvodní stránka webu v daném motivu -->
        <div class="themes">
          <div class="group" role="radiogroup" aria-label={tx().theme}>
            {#each choices?.themes ?? [] as th (th.id)}
              <div class="theme" class:on={options.theme === th.id}>
                <div class="page">
                  {#if home}<iframe title={th.label} srcdoc={homeIn(th.id)} sandbox="" tabindex="-1" aria-hidden="true" scrolling="no"></iframe>{/if}
                </div>
                <button role="radio" aria-checked={options.theme === th.id} title={th.id === "classic" ? tx().classicTitle : undefined}
                  onclick={() => (options.theme = th.id)}>{th.label}</button>
              </div>
            {/each}
          </div>
          <label>{tx().maps}
            <select bind:value={options.maps}>
              <option value="mapy_cz">{tx().mapsCz}</option>
              <option value="google">{tx().mapsGoogle}</option>
              <option value="open_street_map">{tx().mapsOsm}</option>
              <option value="none">{tx().mapsNone}</option>
            </select>
          </label>
        </div>
      </div>
    </div>
  {/if}

  {#if !done}
    <!-- oba řádky mají místo předem, aby okno po dopočítání neposkočilo -->
    <p class="summary">{#if summary}{tx().summary(summary.people, summary.living, summary.pages, summary.portraits, summary.media)}{/if}</p>
    <p class="summary size">
      {#if size}{tx().singleSize(sizeLabel(roughly(lock.on ? size.protected : size.open)))}{/if}
      {#if summary?.portraits && !summary.media}{tx().portraitsHint}{/if}
    </p>
  {/if}
  {#if error}<p class="error">{error}</p>{/if}

  {#snippet footer()}
    {#if done}
      {#if done.index}<button onclick={() => invoke("web_export_open", { path: done!.index })}>{tx().openBrowser}</button>{/if}
      <button class="primary" onclick={onclose}>{tx().finish}</button>
    {:else}
      <button onclick={preview}>{tx().preview}</button>
      <span class="save">
        <button class="primary" onclick={() => (saveMenu = !saveMenu)} title={tx().saveTitle} aria-haspopup="menu" aria-expanded={saveMenu}>{tx().save}</button>
        {#if saveMenu}
          <div class="save-menu" role="menu">
            {#each saveItems() as item (item.label)}
              <button role="menuitem" title={item.title} onclick={() => { saveMenu = false; item.action(); }}>{item.label}</button>
            {/each}
          </div>
        {/if}
      </span>
    {/if}
  {/snippet}
</Modal>
</div>

<WorkWindow {work} title={previewing ? tx().previewTitle : tx().savingTitle} steps={tx().steps} cancelLabel={tx().cancelSave} />

<style>
  .row-select { display: flex; align-items: center; gap: 0.5rem; font-size: 0.9rem; }
  .tabs { display: flex; gap: 0.25rem; margin-bottom: 0.75rem; border-bottom: 1px solid var(--border); }
  .tabs button { border: none; border-bottom: 2px solid transparent; border-radius: 0; background: transparent; }
  .tabs button.active { border-bottom-color: var(--accent); font-weight: 600; }
  .panes { display: grid; }
  .save { position: relative; display: inline-flex; }
  .save-menu {
    position: absolute; right: 0; bottom: calc(100% + 0.3rem); z-index: 5; min-width: 15rem;
    display: flex; flex-direction: column; padding: 0.25rem; border: 1px solid var(--border);
    border-radius: 0.45rem; background: var(--panel, var(--bg)); box-shadow: 0 6px 20px rgb(0 0 0 / 0.18);
  }
  .save-menu button { border: none; background: transparent; text-align: left; padding: 0.4rem 0.7rem; border-radius: 0.3rem; }
  .save-menu button:hover { background: color-mix(in srgb, var(--accent) 12%, transparent); }
  .pane { grid-area: 1 / 1; display: flex; flex-direction: column; gap: 0.7rem; min-width: 0; }
  .pane.hidden { visibility: hidden; pointer-events: none; }
  .profile { max-width: 22rem; }
  .protect { display: flex; flex-direction: column; gap: 0.4rem; padding-left: 1.6rem; }
  .look label { max-width: 22rem; }
  .layout { display: grid; grid-template-columns: 1fr 1fr; gap: 1.2rem; }
  .col { display: flex; flex-direction: column; gap: 0.7rem; min-width: 0; }
  label { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
  textarea { resize: vertical; }
  label.check { flex-direction: row; align-items: center; gap: 0.45rem; color: inherit; font-size: 0.9rem; }
  fieldset { border: 1px solid var(--border); border-radius: 0.5rem; padding: 0.4rem 0.75rem 0.6rem; display: flex; flex-direction: column; gap: 0.3rem; }
  legend { font-size: 0.85rem; color: var(--muted); padding: 0 0.3rem; }
  .privacy { align-content: start; align-items: start; }
  .privacy table { border-collapse: collapse; font-size: 0.85rem; }
  .privacy th { font-weight: normal; color: var(--muted); font-size: 0.78rem; padding: 0 0.4rem 0.2rem; text-align: center; vertical-align: bottom; }
  .privacy th:first-child { text-align: left; padding-left: 0; }
  /* zalomit se smí jen nejdelší záhlaví („jen u zemřelých“) */
  .privacy th:nth-child(2), .privacy th:nth-child(4) { white-space: nowrap; }
  .privacy td { padding: 0.05rem 0.4rem; }
  .privacy td:first-child { padding-left: 0; }
  .privacy td:not(:first-child) { text-align: center; }
  .main-person { display: flex; gap: 0.6rem; align-items: baseline; flex-wrap: wrap; font-size: 0.95rem; }
  .lbl { font-size: 0.85rem; color: var(--muted); }
  .hint, .note { margin: 0; font-size: 0.8rem; color: var(--muted); }
  .scans-hint { padding-left: 1.6rem; }
  .themes { display: grid; grid-template-columns: repeat(auto-fill, minmax(13rem, 1fr)); gap: 0.75rem; }
  /* motivy i výběr map jsou v jedné mřížce, mapy vyplní volné místo za posledním motivem */
  .group { display: contents; }
  .theme { position: relative; border: 1px solid var(--border); border-radius: 0.6rem; overflow: hidden; }
  .theme.on { outline: 2px solid var(--accent); }
  /* stránka třikrát širší než karta, zmenšená na třetinu */
  .page { aspect-ratio: 8 / 5; overflow: hidden; border-bottom: 1px solid var(--border); }
  .page iframe { width: 300%; height: 300%; border: 0; transform: scale(0.33334); transform-origin: 0 0; pointer-events: none; display: block; }
  .theme button { width: 100%; border: 0; border-radius: 0; background: transparent; padding: 0.35rem; font-size: 0.9rem; }
  .theme.on button { font-weight: 600; }
  /* kliknout jde na celou kartu */
  .theme button::after { content: ""; position: absolute; inset: 0; }
  .summary { margin: 0.8rem 0 0; font-size: 0.9rem; line-height: 1.4; min-height: 1.4em; }
  .summary.size { margin-top: 0.2rem; color: var(--muted); }
  .under { display: contents; }
  .done p { margin: 0 0 0.6rem; }
  .error { margin: 0.5rem 0 0; color: var(--danger); }
  @media (max-width: 46rem) { .layout { grid-template-columns: 1fr; } }
</style>
