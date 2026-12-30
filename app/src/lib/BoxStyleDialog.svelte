<script lang="ts">
  import { t } from "$lib/i18n";
  // Obsah boxů: které údaje box ukazuje (šablona řádků s údaji ve složených závorkách)
  // a znění popisku svatby. Ostatní vzhled je v panelu Nastavení stromu.
  import { onMount } from "svelte";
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
    tokenName,
    tokenValue,
    UNION_TOKENS,
    type BoxStyle,
    portraitOnTop,
  } from "./boxStyle";
  import type { NodeBox } from "./treeLayout";
  import { tx as settingsTx } from "./features/tree-settings/texts";
  import { treeFontStyle } from "./features/tree-font/fonts.svelte";

  let {
    style,
    note,
    onapply,
    onclose,
  }: {
    style: BoxStyle;
    /** Na co se změna vzhledu použije (všechny stromy, nebo jen jeden upravený). */
    note?: string;
    onapply: (s: BoxStyle) => void;
    onclose: () => void;
  } = $props();

  // svelte-ignore state_referenced_locally
  let draft = $state<BoxStyle>(localizeStyle(normalizeStyle(structuredClone($state.snapshot(style)))));
  // Vzhled se použije při zavření okna (Zavřít, křížek, Esc, klik mimo okno), jako
  // ostatní okna s úpravami; nezměněný vzhled se znovu neukládá.
  const result = () => canonicalStyle(normalizeStyle($state.snapshot(draft)));
  const start = JSON.stringify(result());
  function close() {
    const next = result();
    if (JSON.stringify(next) === start) onclose();
    else onapply(next);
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

  /** Výchozí řádky a popisek svatby; ostatní vzhled zůstane. */
  function reset() {
    const { lines, wedding } = DEFAULT_BOX;
    draft = localizeStyle(normalizeStyle(structuredClone({ ...$state.snapshot(draft), lines, wedding })));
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
        draft = localizeStyle(canonicalStyle(normalizeStyle($state.snapshot(draft))));
      })
      .catch(() => {});
  });
  const preview = $derived(previewOf(draft));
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
    return { node, ...size, wedding, photo: draft.photo, top: portraitOnTop(draft), shape: draft.portraitShape, font: draft.font };
  }
</script>

{#snippet box(p: ReturnType<typeof previewOf>, clipId: string)}
  <svg style={treeFontStyle(p.font)} width={p.boxW + 2} height={p.boxH + 2 + (p.wedding.length ? 44 : 0)} viewBox="0 0 {p.boxW + 2} {p.boxH + 2 + (p.wedding.length ? 44 : 0)}">
    <g class="node Male" transform="translate(1 1)">
      <TreeBox node={p.node} w={p.boxW} h={p.boxH} photo={p.photo} portraitTop={p.top} portraitShape={p.shape} sample {clipId} />
    </g>
    {#each p.wedding as l, i}
      <text class="wlabel" x={p.boxW / 2} y={p.boxH + 18 + i * 14}>{l}</text>
    {/each}
  </svg>
{/snippet}

<Modal title={settingsTx().windowTitle} onclose={close} wide>
  <div class="cols">
    <div class="panels">
      <div class="form">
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
      <div class="form">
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
      <span class="muted small">{t().boxStyle.preview}</span>
      {@render box(preview, "preview-clip")}
    </div>
  </div>

  {#if note}<p class="scope">{note}</p>{/if}

  {#snippet footer()}
    <button onclick={reset}>{t().boxStyle.default}</button>
    <span class="spacer"></span>
    <button class="primary" onclick={close}>{t().common.close}</button>
  {/snippet}
</Modal>

<style>
  .scope { margin: 1rem 0 0; padding: 0.5rem 0.7rem; border-radius: 6px; background: var(--accent-soft, var(--panel)); border: 1px solid var(--border); }
  /* sloupec náhledu má pevnou šířku a výška okna je stálá, aby se okno při změně řádků nepřestavovalo */
  .cols { display: grid; grid-template-columns: minmax(0, 1fr) minmax(9rem, 12rem); gap: 1rem; align-items: start; height: min(34rem, 58vh); }
  .panels { display: flex; flex-direction: column; gap: 0.75rem; min-width: 0; height: 100%; overflow-y: auto; padding-right: 0.4rem; }
  .form { display: flex; flex-direction: column; gap: 0.75rem; min-width: 0; }
  fieldset { min-inline-size: 0; border: 1px solid var(--border); border-radius: 0.5rem; padding: 0.5rem 0.75rem; display: flex; flex-direction: column; gap: 0.4rem; }
  legend { font-size: 0.85rem; color: var(--muted); padding: 0 0.3rem; }
  .line { display: flex; gap: 0.4rem; align-items: center; }
  .line input:not([type]) { flex: 1; min-width: 0; }
  input.active { border-color: var(--accent); }
  .check { display: inline-flex; align-items: center; gap: 0.3rem; font-size: 0.9rem; white-space: nowrap; }
  .tokens { display: flex; flex-wrap: wrap; gap: 0.3rem; }
  .chip { font-size: 0.8rem; padding: 0.1rem 0.5rem; border-radius: 1rem; }
  .small { font-size: 0.85rem; }
  p.small { margin: 0; }
  .muted { color: var(--muted); }
  .icon { padding: 0.1rem 0.45rem; }
  .spacer { flex: 1; }
  .preview { display: flex; flex-direction: column; gap: 0.3rem; min-width: 0; max-height: 100%; overflow-y: auto; }
  .preview svg { overflow: visible; max-width: 100%; height: auto; }
  .wlabel { font-size: 10.5px; fill: var(--muted); text-anchor: middle; }
</style>
