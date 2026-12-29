<script lang="ts">
  import { t } from "$lib/i18n";
  // Vzhled boxů: které údaje box ukazuje (šablona řádků s údaji ve složených
  // závorkách), šířka boxu, portrét barevně / černobíle / bez a popisek svatby.
  import { onMount, untrack } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import Modal from "./Modal.svelte";
  import TreeBox from "./TreeBox.svelte";
  import {
    autoWidths,
    boxSize,
    DEFAULT_BOX,
    fillLine,
    normalizeStyle,
    canonicalStyle,
    localizeStyle,
    setCustomLabels,
    PERSON_TOKENS,
    personLines,
    PRESETS,
    tokenName,
    tokenValue,
    UNION_TOKENS,
    type BoxStyle,
    portraitOnTop,
    ALT_DEFAULTS,
  } from "./boxStyle";
  import type { NodeBox } from "./treeLayout";
  import { TREE_FONTS, treeFont, treeFontStyle } from "./features/tree-font/fonts.svelte";

  let {
    style,
    title,
    note,
    defaultStyle,
    onmakedefault,
    contentOnly = false,
    onapply,
    onclose,
  }: {
    style: BoxStyle;
    title?: string;
    /** Uložený strom: výchozí vzhled všech stromů, s náhledem a tlačítky pro přenos oběma směry. */
    defaultStyle?: BoxStyle;
    /** Uložit vzhled tohoto stromu jako výchozí pro všechny stromy. */
    onmakedefault?: (s: BoxStyle) => void;
    /** Na co se změna vzhledu použije (všechny stromy, nebo jen jeden upravený). */
    note?: string;
    /** Jen řádky boxu a popisek svatby pod sebou; ostatní vzhled je v panelu Nastavení stromu. */
    contentOnly?: boolean;
    onapply: (s: BoxStyle) => void;
    onclose: () => void;
  } = $props();

  // svelte-ignore state_referenced_locally
  let draft = $state<BoxStyle>(localizeStyle(normalizeStyle(structuredClone($state.snapshot(style)))));
  /** Záložky okna: obsah boxu (šablony a řádky), vzhled boxu, popisek svatby. */
  const TABS = ["content", "look", "wedding"] as const;
  let tab = $state<(typeof TABS)[number]>("content");
  function tabKey(e: KeyboardEvent) {
    const step = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
    if (!step) return;
    e.preventDefault();
    const next = TABS[TABS.indexOf(tab) + step];
    if (!next) return;
    tab = next;
    document.getElementById(`box-tab-${next}`)?.focus();
  }
  /** Věková hranice dětí zemřelých v útlém věku (pamatuje se i po vypnutí, než se okno zavře). */
  let youngAge = $state(untrack(() => draft.youngDead) ?? 15);
  // Vzhled se použije při zavření okna (Zavřít, křížek, Esc, klik mimo okno), jako
  // ostatní okna s úpravami; nezměněný vzhled se znovu neukládá.
  const result = () => canonicalStyle(normalizeStyle($state.snapshot(draft)));
  const start = JSON.stringify(result());
  function close() {
    const next = result();
    if (JSON.stringify(next) === start) onclose();
    else onapply(next);
  }
  // výchozí vzhled (jen u uloženého stromu): po „Použít jako výchozí“ se náhled hned obnoví
  // svelte-ignore state_referenced_locally
  let defaults = $state<BoxStyle | null>(defaultStyle ? localizeStyle(normalizeStyle(structuredClone($state.snapshot(defaultStyle)))) : null);
  const same = $derived(!!defaults && JSON.stringify(result()) === JSON.stringify(canonicalStyle(normalizeStyle($state.snapshot(defaults)))));
  function makeDefault() {
    const next = result();
    onmakedefault?.(next);
    defaults = localizeStyle(normalizeStyle(structuredClone(next)));
  }
  function takeDefault() {
    if (defaults) draft = localizeStyle(normalizeStyle(structuredClone($state.snapshot(defaults))));
  }
  /** Pole, do kterého se vkládá údaj kliknutím (osoba: číslo řádku, svatba: "w0"/"w1"). */
  let focused = $state<number | string>(0);
  const inputs: Record<string, HTMLInputElement | null> = $state({});

  function insert(token: string) {
    const key = String(focused);
    const el = inputs[key];
    const text = `{${token}}`;
    const apply = (old: string) => {
      const at = el?.selectionStart ?? old.length;
      const end = el?.selectionEnd ?? at;
      const pre = old.slice(0, at);
      const sep = pre && !/\s$/.test(pre) ? " " : "";
      return { value: pre + sep + text + old.slice(end), caret: (pre + sep + text).length };
    };
    if (typeof focused === "number") {
      const line = draft.lines[focused];
      if (!line) return;
      const r = apply(line.text);
      line.text = r.value;
      queueMicrotask(() => el?.setSelectionRange(r.caret, r.caret));
    } else {
      const i = Number(focused.slice(1));
      while (draft.wedding.length <= i) draft.wedding.push("");
      const r = apply(draft.wedding[i]);
      draft.wedding[i] = r.value;
    }
    el?.focus();
  }

  function addLine() {
    draft.lines.push({ text: "", bold: false });
    focused = draft.lines.length - 1;
  }

  function preset(p: Partial<BoxStyle>) {
    draft = localizeStyle(normalizeStyle({ ...$state.snapshot(draft), wide: false, ...structuredClone(p) }));
  }

  /** Výchozí: celý vzhled, nebo jen to, co okno ukazuje. */
  function reset() {
    const { lines, wedding } = DEFAULT_BOX;
    draft = localizeStyle(normalizeStyle(structuredClone(contentOnly ? { ...$state.snapshot(draft), lines, wedding } : DEFAULT_BOX)));
  }

  const weddingOn = $derived(draft.wedding.some((l) => l.trim()));
  function setWedding(on: boolean) {
    draft.wedding = on ? [`⚭ {${tokenName("wedding")}}`, `{${tokenName("wedding_place")}}`] : [];
  }

  // náhled se smyšlenou osobou
  const sample: Record<string, string> = {
    given: "Jan",
    surname: "Novák",
    birth_surname: "Novák",
    title_before: "Ing.",
    nickname: "Honza",
    birth: "12.3.1901",
    birth_place: "Brno",
    baptism: "14.3.1901",
    death: "5.11.1975",
    death_place: "Praha",
    death_cause: "",
    burial: "8.11.1975",
    burial_place: "Praha-Olšany",
    age: "74",
    get occupation() { return t().boxStyle.sampleOccupation; },
    get occupation_all() { return t().boxStyle.sampleOccupations; },
    get education() { return t().boxStyle.sampleEducation; },
    residence: "Brno",
    ident: "42",
  };
  /** Pojmenované vlastní údaje otevřeného rodokmenu (klíče custom1 …), v okně pod svým názvem. */
  let customKeys = $state<string[]>([]);
  onMount(() => {
    invoke<string[]>("custom_labels")
      .then((l) => {
        customKeys = setCustomLabels(l);
        // v náhledu ukáže vlastní údaj jeho název
        for (const k of customKeys) sample[k] = tokenName(k);
        // šablona se pevnými značkami {vlastní 1} se ukáže s názvy údajů
        const relabel = (s: BoxStyle) => localizeStyle(canonicalStyle(normalizeStyle($state.snapshot(s))));
        draft = relabel(draft);
        if (defaults) defaults = relabel(defaults);
      })
      .catch(() => {});
  });
  function setWidth(mode: "auto" | "normal" | "wide") {
    draft.auto = mode === "auto";
    draft.wide = mode === "wide";
  }
  const preview = $derived(previewOf(draft));
  const defaultPreview = $derived(defaults ? previewOf(defaults) : null);
  const person = { id: 0, name: "Jan Novák", sex: "Male" as const, living: false, birth: "12.3.1901", death: "5.11.1975", portrait: 0 };
  /** Smyšlené údaje svatby pro náhled a ukázky. */
  const sampleUnion: Record<string, string> = { wedding: "1.5.1925", wedding_place: "Olomouc" };
  /** Popisek čipu po najetí myší: co údaj ukazuje a ukázka u smyšlené osoby. */
  function hint(key: string, union = false): string {
    const what = t().boxTokenHints[key] ?? "";
    const value = union ? (sampleUnion[key] ?? "") : tokenValue(person, sample, key);
    return value ? `${what}\n${t().boxStyle.example(value)}` : what;
  }
  function previewOf(draft: BoxStyle) {
    const size = boxSize(draft);
    if (draft.auto) {
      const w = autoWidths([person], { people: new Map([[0, sample]]), unions: new Map() }, draft)?.get(0);
      if (w) size.boxW = w;
    }
    const node: NodeBox = {
      key: "preview",
      person,
      x: 0,
      y: 0,
      root: false,
      hasParents: false,
      hasChildren: false,
      parentsShown: false,
      childrenShown: false,
      lines: personLines(person, sample, draft, size.boxW),
    };
    const wedding = draft.wedding
      .filter((l) => l.trim())
      .map((l) => fillLine(l, (tok) => (tok === tokenName("wedding") ? sampleUnion.wedding : tok === tokenName("wedding_place") ? sampleUnion.wedding_place : "")));
    return { node, ...size, wedding, photo: draft.photo, top: portraitOnTop(draft), font: draft.font };
  }
</script>

{#snippet box(p: ReturnType<typeof previewOf>, clipId: string)}
  <svg style={treeFontStyle(p.font)} width={p.boxW + 2} height={p.boxH + 2 + (p.wedding.length ? 44 : 0)} viewBox="0 0 {p.boxW + 2} {p.boxH + 2 + (p.wedding.length ? 44 : 0)}">
    <g class="node Male" transform="translate(1 1)">
      <TreeBox node={p.node} w={p.boxW} h={p.boxH} photo={p.photo} portraitTop={p.top} sample {clipId} />
    </g>
    {#each p.wedding as l, i}
      <text class="wlabel" x={p.boxW / 2} y={p.boxH + 18 + i * 14}>{l}</text>
    {/each}
  </svg>
{/snippet}

<Modal title={title ?? t().boxStyle.title} onclose={close} wide>
  <div class="cols" class:plain={contentOnly}>
    {#if !contentOnly}
    <!-- záložky vlevo jako v Nastavení; všechny leží v jedné buňce, takže okno má stálou velikost -->
    <div class="tabs" role="tablist" aria-orientation="vertical" aria-label={t().boxStyle.title}>
      {#each TABS as g (g)}
        <button
          id="box-tab-{g}"
          role="tab"
          aria-selected={tab === g}
          aria-controls="box-panel-{g}"
          tabindex={tab === g ? 0 : -1}
          onclick={() => (tab = g)}
          onkeydown={tabKey}
        >{t().boxStyle.tabs[g]}</button>
      {/each}
    </div>
    {/if}
    <div class="panels">
      <div id="box-panel-content" class="form" role={contentOnly ? undefined : "tabpanel"} aria-labelledby={contentOnly ? undefined : "box-tab-content"} hidden={!contentOnly && tab !== "content"}>
        {#if !contentOnly}
        <div class="presets-block">
          <span class="muted small">{t().boxStyle.presets}</span>
          <div class="presets">
            {#each PRESETS as p (p.label)}<button class="small" onclick={() => preset(p.style)}>{p.label}</button>{/each}
          </div>
        </div>
        {/if}

        <fieldset>
          <legend>{t().boxStyle.lines}</legend>
          {#each draft.lines as line, i (i)}
            <div class="line">
              <input
                bind:this={inputs[String(i)]}
                bind:value={line.text}
                onfocus={() => (focused = i)}
                class:active={focused === i}
                placeholder={t().boxStyle.linePlaceholder}
                aria-label={t().boxStyle.line(i + 1)}
              />
              <label class="check" title={t().boxStyle.boldTitle}><input type="checkbox" bind:checked={line.bold} /> {t().boxStyle.bold}</label>
              <button class="icon" onclick={() => draft.lines.splice(i, 1)} disabled={draft.lines.length < 2} title={t().boxStyle.removeLine} aria-label={t().boxStyle.removeLine}>✕</button>
            </div>
          {/each}
          <button class="small" onclick={addLine} disabled={draft.lines.length >= 8}>{t().boxStyle.addLine}</button>
          <p class="muted small">{t().boxStyle.tokensHint}</p>
          <div class="tokens">
            {#each PERSON_TOKENS as tk (tk.key)}
              <button class="chip" title={hint(tk.key)} onclick={() => insert(tokenName(tk.key))} disabled={typeof focused !== "number"}>{tokenName(tk.key)}</button>
            {/each}
            {#each customKeys as key (key)}
              <button class="chip custom" title={t().boxStyle.customTitle} onclick={() => insert(tokenName(key))} disabled={typeof focused !== "number"}>{tokenName(key)}</button>
            {/each}
          </div>
        </fieldset>

      </div>
      {#if !contentOnly}
      <div id="box-panel-look" class="form" role="tabpanel" aria-labelledby="box-tab-look" hidden={tab !== "look"}>
        <div class="row">
          <!-- jedna volba šířky: podle textu (proměnná), základní, nebo široké (obě stejně široké) -->
          <span class="muted">{t().boxStyle.width}</span>
          <label class="check" title={t().boxStyle.autoTitle}><input type="radio" name="box-width" checked={!!draft.auto} onchange={() => setWidth("auto")} /> {t().boxStyle.widthAuto}</label>
          <label class="check"><input type="radio" name="box-width" checked={!draft.auto && !draft.wide} onchange={() => setWidth("normal")} /> {t().boxStyle.widthNormal}</label>
          <label class="check"><input type="radio" name="box-width" checked={!draft.auto && draft.wide} onchange={() => setWidth("wide")} /> {t().boxStyle.widthWide}</label>
        </div>
        <div class="row">
          <span class="muted">{t().boxStyle.portrait}</span>
          <label class="check"><input type="radio" bind:group={draft.photo} value="color" /> {t().boxStyle.color}</label>
          <label class="check"><input type="radio" bind:group={draft.photo} value="gray" /> {t().boxStyle.gray}</label>
          <label class="check"><input type="radio" bind:group={draft.photo} value="none" /> {t().boxStyle.none}</label>
        </div>
        <div class="row">
          <span class="muted">{t().boxStyle.portraitPlace}</span>
          <label class="check"><input type="radio" name="portrait-place" checked={!draft.portraitTop} disabled={draft.photo === "none"} onchange={() => (draft.portraitTop = false)} /> {t().boxStyle.portraitLeft}</label>
          <label class="check" title={t().boxStyle.portraitTopTitle}><input type="radio" name="portrait-place" checked={!!draft.portraitTop} disabled={draft.photo === "none"} onchange={() => (draft.portraitTop = true)} /> {t().boxStyle.portraitTop}</label>
        </div>

        <label class="row" title={t().boxStyle.fontTitle}>
          <span class="muted">{t().boxStyle.font}</span>
          <select data-option="font" value={draft.font ?? ""} onchange={(e) => (draft.font = treeFont(e.currentTarget.value))}>
            <option value="">{t().boxStyle.fonts.default}</option>
            {#each TREE_FONTS as f (f)}<option value={f}>{t().boxStyle.fonts[f]}</option>{/each}
          </select>
        </label>

        <div class="row" title={t().boxStyle.youngDeadTitle}>
          <label class="check"><input type="checkbox" data-option="young-dead" checked={!!draft.youngDead} onchange={(e) => (draft.youngDead = (e.currentTarget as HTMLInputElement).checked ? youngAge : undefined)} /> {t().boxStyle.youngDead}</label>
          <input
            type="number"
            class="age"
            min="1"
            max="30"
            value={youngAge}
            disabled={!draft.youngDead}
            aria-label={`${t().boxStyle.youngDead} … ${t().boxStyle.youngDeadAfter}`}
            oninput={(e) => {
              const n = Math.round(Number((e.currentTarget as HTMLInputElement).value));
              if (n >= 1 && n <= 30) {
                youngAge = n;
                draft.youngDead = n;
              }
            }}
          />
          <span>{t().boxStyle.youngDeadAfter}</span>
        </div>
        <div class="row" title={t().boxStyle.altGenTitle}>
          <label class="check"><input type="checkbox" data-option="alt-gen" bind:checked={draft.altGen} /> {t().boxStyle.altGen}</label>
          {#each [0, 1] as i (i)}
            <input
              type="color"
              class="swatch"
              data-option="alt-color-{i}"
              value={draft.altColors?.[i] ?? ALT_DEFAULTS[i]}
              disabled={!draft.altGen}
              title={i === 0 ? t().boxStyle.altColorRoot : t().boxStyle.altColorNext}
              aria-label={i === 0 ? t().boxStyle.altColorRoot : t().boxStyle.altColorNext}
              oninput={(e) => {
                const c = [...(draft.altColors ?? ALT_DEFAULTS)] as [string, string];
                c[i] = (e.currentTarget as HTMLInputElement).value;
                draft.altColors = c;
              }}
            />
          {/each}
          {#if draft.altColors}
            <button data-option="alt-colors-reset" disabled={!draft.altGen} onclick={() => (draft.altColors = undefined)}>{t().boxStyle.altColorsReset}</button>
          {/if}
        </div>

      </div>
      {/if}
      <div id="box-panel-wedding" class="form" role={contentOnly ? undefined : "tabpanel"} aria-labelledby={contentOnly ? undefined : "box-tab-wedding"} hidden={!contentOnly && tab !== "wedding"}>
        <fieldset>
          <legend><label class="check"><input type="checkbox" checked={weddingOn} onchange={(e) => setWedding((e.currentTarget as HTMLInputElement).checked)} /> {t().boxStyle.wedding}</label></legend>
          {#if weddingOn}
            {#each [0, 1] as i (i)}
              <input
                bind:this={inputs[`w${i}`]}
                value={draft.wedding[i] ?? ""}
                oninput={(e) => {
                  while (draft.wedding.length <= i) draft.wedding.push("");
                  draft.wedding[i] = (e.currentTarget as HTMLInputElement).value;
                }}
                onfocus={() => (focused = `w${i}`)}
                class:active={focused === `w${i}`}
                aria-label={t().boxStyle.weddingLine(i + 1)}
              />
            {/each}
            <div class="tokens">
              {#each UNION_TOKENS as tk (tk.key)}
                <button class="chip" title={hint(tk.key, true)} onclick={() => insert(tokenName(tk.key))} disabled={typeof focused === "number"}>{tokenName(tk.key)}</button>
              {/each}
            </div>
          {/if}
        </fieldset>
      </div>
    </div>

    <div class="preview">
      {#if defaultPreview}
        <!-- uložený strom: jeho vzhled a výchozí vzhled pod sebou -->
        <span class="muted small">{t().boxStyle.thisTree}</span>
        {@render box(preview, "preview-clip")}
        <span class="muted small sep">{t().boxStyle.defaultLook}</span>
        {@render box(defaultPreview, "preview-default-clip")}
        {#if same}<span class="muted small">{t().boxStyle.sameAsDefault}</span>{/if}
      {:else}
        <span class="muted small">{t().boxStyle.preview}</span>
        {@render box(preview, "preview-clip")}
      {/if}
    </div>
  </div>

  <!-- vždy dole: čeho se změna týká a u uloženého stromu přenos vzhledu oběma směry -->
  {#if note || defaultPreview}
    <div class="bottom">
      {#if note}<p class="scope">{note}</p>{/if}
      {#if defaultPreview}
        <div class="row">
          <button class="small" onclick={makeDefault} disabled={same} title={t().boxStyle.makeDefaultTitle}>{t().boxStyle.makeDefault}</button>
          <button class="small" onclick={takeDefault} disabled={same} title={t().boxStyle.takeDefaultTitle}>{t().boxStyle.takeDefault}</button>
        </div>
      {/if}
    </div>
  {/if}

  {#snippet footer()}
    <button onclick={reset}>{t().boxStyle.default}</button>
    <span class="spacer"></span>
    <button class="primary" onclick={close}>{t().common.close}</button>
  {/snippet}
</Modal>

<style>
  .scope { margin: 0; padding: 0.5rem 0.7rem; border-radius: 6px; background: var(--accent-soft, var(--panel)); border: 1px solid var(--border); }
  /* sloupec náhledu má pevnou šířku a výška okna je stálá, aby se okno při změně šablony, šířky boxu ani záložky nepřestavovalo */
  /* okno má stálou velikost: výška pevná (obsah záložky se posouvá uvnitř), náhled se při úzkém okně zmenší */
  .cols { display: grid; grid-template-columns: 7.5rem minmax(0, 1fr) minmax(9rem, 12rem); gap: 1rem; align-items: start; height: min(34rem, 58vh); }
  /* jen obsah: bez záložek, řádky boxu a popisek svatby pod sebou */
  .cols.plain { grid-template-columns: minmax(0, 1fr) minmax(9rem, 12rem); }
  .cols.plain .panels { display: flex; flex-direction: column; align-items: stretch; gap: 0.75rem; }
  .tabs { display: flex; flex-direction: column; gap: 0.15rem; border-right: 1px solid var(--border); padding-right: 0.6rem; align-self: stretch; }
  .tabs button { text-align: left; border: none; background: none; padding: 0.45rem 0.6rem; border-radius: 0.4rem; color: var(--text); }
  .tabs button:hover { background: var(--hover); }
  .tabs button[aria-selected="true"] { background: var(--selected); color: var(--accent); font-weight: 600; }
  .panels { display: grid; grid-template-columns: minmax(0, 1fr); align-items: start; min-width: 0; height: 100%; overflow-y: auto; padding-right: 0.4rem; }
  .panels > [role="tabpanel"] { grid-area: 1 / 1; }
  .panels > [role="tabpanel"][hidden] { display: flex; visibility: hidden; }
  .form { display: flex; flex-direction: column; gap: 0.75rem; min-width: 0; }
  .bottom { display: flex; flex-direction: column; gap: 0.5rem; margin-top: 1rem; }
  fieldset { min-inline-size: 0; border: 1px solid var(--border); border-radius: 0.5rem; padding: 0.5rem 0.75rem; display: flex; flex-direction: column; gap: 0.4rem; }
  legend { font-size: 0.85rem; color: var(--muted); padding: 0 0.3rem; }
  .line { display: flex; gap: 0.4rem; align-items: center; }
  .line input:not([type]) { flex: 1; min-width: 0; }
  input.active { border-color: var(--accent); }
  .check { display: inline-flex; align-items: center; gap: 0.3rem; font-size: 0.9rem; white-space: nowrap; }
  .row { display: flex; gap: 0.6rem; align-items: center; flex-wrap: wrap; }
  .presets-block { display: flex; flex-direction: column; gap: 0.3rem; }
  .presets { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 0.4rem; }
  .presets button { font-size: 0.8rem; padding: 0.3rem 0.35rem; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .tokens { display: flex; flex-wrap: wrap; gap: 0.3rem; }
  .chip { font-size: 0.8rem; padding: 0.1rem 0.5rem; border-radius: 1rem; }
  .small { font-size: 0.85rem; }
  p.small { margin: 0; }
  .muted { color: var(--muted); }
  .icon { padding: 0.1rem 0.45rem; }
  .spacer { flex: 1; }
  .preview { display: flex; flex-direction: column; gap: 0.3rem; min-width: 0; max-height: 100%; overflow-y: auto; }
  .preview svg { overflow: visible; max-width: 100%; height: auto; }
  .preview .sep { margin-top: 0.8rem; padding-top: 0.6rem; border-top: 1px solid var(--border); }
  .wlabel { font-size: 10.5px; fill: var(--muted); text-anchor: middle; }
  .age { width: 4rem; }
  .swatch { width: 2.2rem; height: 1.7rem; padding: 0.1rem; cursor: pointer; }
  .swatch:disabled { opacity: 0.45; cursor: default; }
</style>
