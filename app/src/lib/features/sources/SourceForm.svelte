<script lang="ts">
  // Údaje pramene: název, původce, archiv, signatura, odkaz a poznámka. Pod nimi rozsah:
  // co v knize je (narození, oddaní, zemřelí), období a obce. Název a rozsah se doplňují
  // navzájem („Matrika N Zhoř 1843–1892“), u citovaného pramene jde rozsah převzít z citací.
  import { invoke } from "@tauri-apps/api/core";
  import { untrack } from "svelte";
  import { tx } from "./texts";
  import OpenLink from "./OpenLink.svelte";
  import { SCOPE_KINDS, isEmptyScope, scopeText, type SourceData, type SourceScope } from "./state.svelte";
  import { composeTitle, patchTitle } from "./titleSync";
  import ArchiveDialog from "./ArchiveDialog.svelte";

  let {
    data = $bindable(),
    inferred = null,
    onexisting,
  }: {
    data: SourceData;
    /** Rozsah odhadnutý z citací (jen u existujícího pramene). */
    inferred?: SourceScope | null;
    /** Jen u nového pramene: průvodce našel knihu, kterou už rodokmen má, a uživatel ji chce použít. */
    onexisting?: (id: number) => void;
  } = $props();

  /** Rozsah, který právě odpovídá názvu. Políčka, která se s ním shodují (nebo jsou prázdná),
   *  se při změně názvu doplní znovu; co uživatel nastavil jinak, zůstane. */
  let synced: SourceScope = untrack(() => $state.snapshot(data.scope));
  /** Název, který složila Atavia (dokud ho uživatel nepřepíše, skládá se celý znovu). */
  let generated: string | null = $state(null);
  /** Název, který jsme právě sami zapsali (ten se znovu neodhaduje). */
  let ownTitle: string | null = null;
  /** Rozsah, který formulář sám odhadl z názvu; údaje z archivu mají před odhadem přednost. */
  let titleGuess: SourceScope | null = $state(null);
  /** Rejstřík z archivu: složený název začíná „Index“, ne „Matrika“. */
  let isIndex = false;
  let first = true;
  let guessed = $state(false);
  let placesText = $state(untrack(() => data.scope.places.join(", ")));

  const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    const title = data.title;
    if (title === ownTitle) return;
    clearTimeout(timer);
    // smazaný název o rozsahu nic neříká: vyplněný rozsah zůstane a složí se z něj nový název
    if (!title.trim()) return;
    timer = setTimeout(async () => {
      let g: SourceScope;
      try {
        g = await invoke<SourceScope>("source_guess_scope", { title });
      } catch {
        return; // odhad je jen pomoc
      }
      if (data.title !== title) return;
      const s = data.scope;
      // u existujícího pramene se při otevření nic nemění, jen se zapamatuje, co říká název
      const fill = !(first && !isEmptyScope(s));
      first = false;
      const prev = synced;
      let changed = false;
      if (fill && (same(s.kinds, prev.kinds) || !s.kinds.length) && !same(s.kinds, g.kinds)) {
        s.kinds = g.kinds;
        changed = true;
      }
      const noYears = s.from == null && s.to == null;
      if (fill && ((s.from === prev.from && s.to === prev.to) || noYears) && (s.from !== g.from || s.to !== g.to)) {
        s.from = g.from;
        s.to = g.to;
        changed = true;
      }
      if (fill && (same(s.places, prev.places) || !s.places.length) && !same(s.places, g.places)) {
        s.places = g.places;
        placesText = g.places.join(", ");
        changed = true;
      }
      synced = g;
      titleGuess = fill ? g : null;
      if (changed) guessed = !isEmptyScope(s);
    }, 250);
    return () => clearTimeout(timer);
  });

  /** Po změně políček dole upraví název nahoře. */
  function syncTitle() {
    guessed = false;
    titleGuess = null;
    const after = $state.snapshot(data.scope) as SourceScope;
    const current = data.title.trim();
    const compose = !current || current === generated;
    const next = compose
      ? composeTitle(after, tx().kindShort, isIndex ? tx().indexWord : tx().registerWord)
      : patchTitle(data.title, synced, after, tx().kindShort);
    if (compose) generated = next;
    synced = after;
    if (next !== data.title) {
      ownTitle = next;
      data.title = next;
    }
  }

  function toggleKind(k: string) {
    const kinds = data.scope.kinds.includes(k) ? data.scope.kinds.filter((x) => x !== k) : [...data.scope.kinds, k];
    data.scope.kinds = SCOPE_KINDS.filter((x) => kinds.includes(x));
    syncTitle();
  }

  function year(value: string): number | null {
    const n = parseInt(value, 10);
    return Number.isFinite(n) ? n : null;
  }

  function setYear(which: "from" | "to", value: string) {
    const y = year(value);
    data.scope[which] = y;
    // název se mění až s celým letopočtem, ne při psaní „18…“
    if (y == null || y >= 1000) syncTitle();
  }

  function setPlaces(value: string) {
    placesText = value;
    data.scope.places = value.split(/[,;\n]/).map((p) => p.trim()).filter(Boolean);
    syncTitle();
  }

  let archive = $state(false);

  /** Co uživatel opravdu vyplnil: bez názvu složeného Atavií a bez rozsahu odhadnutého z názvu. */
  function filledByUser(): SourceData {
    const now = $state.snapshot(data) as SourceData;
    const s = now.scope;
    const g = titleGuess;
    return {
      ...now,
      title: now.title.trim() === generated ? "" : now.title,
      scope: {
        kinds: g && same(s.kinds, g.kinds) ? [] : s.kinds,
        from: g && s.from === g.from && s.to === g.to ? null : s.from,
        to: g && s.from === g.from && s.to === g.to ? null : s.to,
        places: g && same(s.places, g.places) ? [] : s.places,
      },
    };
  }

  /** Údaje z průvodce. Název se složí z rozsahu, jen když ho uživatel nenapsal. */
  function fillFromArchive(next: SourceData, index: boolean) {
    isIndex = index;
    clearTimeout(timer);
    first = false;
    const compose = !data.title.trim() || data.title.trim() === generated;
    data = { ...next, title: data.title };
    placesText = next.scope.places.join(", ");
    guessed = false;
    titleGuess = null;
    if (compose) {
      synced = $state.snapshot(data.scope) as SourceScope;
      generated = composeTitle(synced, tx().kindShort, isIndex ? tx().indexWord : tx().registerWord);
      ownTitle = generated;
      data.title = generated;
    } else {
      // název zůstává uživatelův, nesmí doplněný rozsah znovu přepsat
      ownTitle = data.title;
    }
  }

  function useInferred() {
    if (!inferred) return;
    data.scope = $state.snapshot(inferred);
    placesText = inferred.places.join(", ");
    syncTitle();
  }
</script>

<div class="form">
  <div><button type="button" title={tx().archiveOpenTitle} onclick={() => (archive = true)}>📋 {tx().archiveOpen}</button></div>
  <label>{tx().sourceTitle}
    <!-- svelte-ignore a11y_autofocus -->
    <input bind:value={data.title} placeholder={tx().titlePlaceholder} autofocus />
    <span class="title-hint">{tx().titleHint}</span>
  </label>
  <label>{tx().author}<input bind:value={data.author} placeholder={tx().authorPlaceholder} /></label>
  <div class="two">
    <label>{tx().repository}<input bind:value={data.repository} placeholder={tx().repositoryPlaceholder} list="source-repos" /></label>
    <label>{tx().callNumber}<input bind:value={data.call_number} /></label>
  </div>
  <label>{tx().url}<span class="url"><input bind:value={data.url} placeholder="https://…" /><OpenLink url={data.url} /></span></label>
  <label>{tx().note}<textarea rows="2" bind:value={data.note}></textarea></label>

  <fieldset class="scope" class:guessed>
    <legend>{tx().scopeLegend}</legend>
    <div class="kinds">
      {#each SCOPE_KINDS as k (k)}
        <button
          type="button"
          class="chip"
          class:on={data.scope.kinds.includes(k)}
          aria-pressed={data.scope.kinds.includes(k)}
          onclick={() => toggleKind(k)}
        ><b>{tx().kindShort[k]}</b> {tx().kindName[k]}</button>
      {/each}
    </div>
    <div class="period">
      <label>{tx().period}
        <span class="years">
          <input type="number" min="1000" max="2100" placeholder={tx().periodFrom} value={data.scope.from ?? ""} oninput={(e) => setYear("from", e.currentTarget.value)} />
          –
          <input type="number" min="1000" max="2100" placeholder={tx().periodTo} value={data.scope.to ?? ""} oninput={(e) => setYear("to", e.currentTarget.value)} />
        </span>
      </label>
      <label class="places">{tx().places}
        <input value={placesText} placeholder={tx().placesPlaceholder} list="places" oninput={(e) => setPlaces(e.currentTarget.value)} />
      </label>
    </div>
    {#if guessed}
      <p class="hint">✨ {tx().guessed}</p>
    {:else if inferred && !isEmptyScope(inferred) && JSON.stringify(inferred) !== JSON.stringify($state.snapshot(data.scope))}
      <p class="hint">{tx().fromCitations(scopeText(inferred))} <button type="button" class="link" onclick={useInferred}>{tx().useInferred}</button></p>
    {:else}
      <p class="muted">{tx().scopeHint}</p>
    {/if}
  </fieldset>
</div>

{#if archive}
  <ArchiveDialog current={filledByUser()} {onexisting} onfill={fillFromArchive} onclose={() => (archive = false)} />
{/if}

<style>
  .form { display: flex; flex-direction: column; gap: 0.5rem; }
  label { display: flex; flex-direction: column; gap: 0.15rem; font-size: 0.85rem; color: var(--muted); }
  input, textarea { color: var(--ink); font-size: 0.95rem; }
  /* nápověda v prázdném políčku se nesmí plést s vyplněnou hodnotou */
  input::placeholder, textarea::placeholder { color: var(--muted); opacity: 0.6; font-style: italic; }
  .title-hint { font-size: 0.75rem; color: var(--muted); }
  .url { display: flex; align-items: center; gap: 0.25rem; }
  .url input { flex: 1; min-width: 0; }
  .two { display: grid; grid-template-columns: 2fr 1fr; gap: 0.5rem; }
  /* fieldset se jinak nezúží pod obsah a v užším okně přeteče */
  .scope { min-width: 0; border: 1px solid var(--border); border-radius: 0.4rem; padding: 0.4rem 0.6rem 0.5rem; margin: 0.2rem 0 0; display: flex; flex-direction: column; gap: 0.4rem; }
  .scope.guessed { border-color: var(--accent); }
  legend { font-size: 0.85rem; color: var(--muted); padding: 0 0.3rem; }
  .kinds { display: flex; gap: 0.35rem; flex-wrap: wrap; }
  .chip { border-radius: 1rem; padding: 0.15rem 0.7rem; font-size: 0.85rem; }
  .chip.on { background: var(--accent); color: var(--accent-fg, #fff); border-color: var(--accent); }
  .period { display: grid; grid-template-columns: auto minmax(0, 1fr); gap: 0.6rem; }
  .places input { width: 100%; min-width: 0; box-sizing: border-box; }
  .years { display: flex; align-items: center; gap: 0.3rem; color: var(--muted); }
  .years input { width: 5.5rem; }
  .hint, .muted { margin: 0; font-size: 0.8rem; }
  .hint { color: var(--ink); }
  .muted { color: var(--muted); }
  .link { border: none; background: transparent; color: var(--accent); padding: 0; font-size: 0.8rem; }
</style>
