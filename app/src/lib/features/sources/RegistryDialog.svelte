<script lang="ts">
  // Převod poznámek „Informace o matrikách“ z Ancestry 1 na prameny. Atavia navrhne skupiny
  // řádků (jedna kniha = jeden pramen), uživatel je v náhledu upraví: nový nebo existující
  // pramen, název, sloučení skupin, přesun řádku jinam, vynechání. Pak převod jedním krokem.
  import { invoke } from "@tauri-apps/api/core";
  import Modal from "$lib/Modal.svelte";
  import { eventLabel } from "$lib/labels";
  import type { Edited } from "$lib/types";
  import { errorText } from "$lib/util";
  import type { AppApi } from "../types";
  import { sourcesState } from "./state.svelte";
  import { tx } from "./texts";

  interface Line {
    person: number;
    name: string;
    text: string;
    book: string;
    page: string;
    url: string;
    event_kind: string | null;
    event: number | null;
    /** Jen v náhledu: řádek se nepřevede. */
    skip?: boolean;
  }
  interface Group {
    key: number;
    title: string;
    source: number | null;
    recognized: boolean;
    lines: Line[];
    open: boolean;
  }

  let { app, onclose }: { app: AppApi; onclose: () => void } = $props();

  let groups: Group[] = $state([]);
  let loading = $state(true);
  let remove = $state(true);
  let error = $state("");
  let busy = $state(false);
  let nextKey = 0;

  invoke<Omit<Group, "key" | "open">[]>("registry_plan")
    .then((g) => {
      groups = g.map((x) => ({ ...x, key: nextKey++, open: !x.recognized }));
      loading = false;
    })
    .catch((e) => {
      error = errorText(e);
      loading = false;
    });

  const sources = $derived([...sourcesState.list].sort((a, b) => a.title.localeCompare(b.title, "cs")));
  const chosen = $derived(groups.flatMap((g) => g.lines.filter((l) => !l.skip)));
  const recognizedLines = $derived(groups.filter((g) => g.recognized).reduce((n, g) => n + g.lines.length, 0));
  const allLines = $derived(groups.reduce((n, g) => n + g.lines.length, 0));

  function people(g: Group): number {
    return new Set(g.lines.map((l) => l.person)).size;
  }

  function groupName(g: Group): string {
    if (g.source !== null) return sourcesState.list.find((s) => s.id === g.source)?.title ?? g.title;
    return g.title || tx().regUntitled;
  }

  function mergeInto(from: Group, to: number) {
    const target = groups.find((g) => g.key === to);
    if (!target || target === from) return;
    target.lines.push(...from.lines);
    target.recognized ||= from.recognized;
    groups = groups.filter((g) => g !== from);
  }

  function moveLine(from: Group, line: Line, to: string) {
    from.lines = from.lines.filter((l) => l !== line);
    if (to === "new") {
      groups.push({ key: nextKey++, title: line.book || line.text, source: null, recognized: true, lines: [line], open: true });
    } else {
      groups.find((g) => g.key === Number(to))?.lines.push(line);
    }
    if (!from.lines.length) groups = groups.filter((g) => g !== from);
  }

  /** Rozdělí zápis před řádkem `at` jeho textu: zbytek bude samostatný zápis u téže osoby. */
  function splitAt(g: Group, line: Line, at: number) {
    const rows = line.text.split("\n");
    const rest: Line = { ...line, text: rows.slice(at).join("\n"), book: "", page: "", url: "", event_kind: null, event: null };
    line.text = rows.slice(0, at).join("\n");
    g.lines.splice(g.lines.indexOf(line) + 1, 0, rest);
  }

  /** Předchozí zápis téže osoby ve skupině (ke spojení). */
  function previousOf(g: Group, line: Line): Line | undefined {
    const i = g.lines.indexOf(line);
    return i > 0 && g.lines[i - 1].person === line.person ? g.lines[i - 1] : undefined;
  }

  function joinPrevious(g: Group, line: Line) {
    const prev = previousOf(g, line);
    if (!prev) return;
    prev.text = `${prev.text}\n${line.text}`;
    g.lines = g.lines.filter((l) => l !== line);
  }

  function setGroupSkip(g: Group, skip: boolean) {
    for (const l of g.lines) l.skip = skip;
  }

  async function convert() {
    busy = true;
    error = "";
    try {
      const payload = groups
        .map((g) => ({ title: g.title, source: g.source, recognized: g.recognized, lines: g.lines.filter((l) => !l.skip) }))
        .filter((g) => g.lines.length);
      const edited = await invoke<Edited<number>>("registry_apply", { groups: payload, remove });
      app.applyEdited(edited);
      app.notify(tx().regDone(edited.value));
      onclose();
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

<Modal title={tx().regTitle} {onclose} wide>
  {#if loading}
    <p class="muted">{tx().regLoading}</p>
  {:else if !allLines}
    <p class="muted">{tx().regNothing}</p>
  {:else}
    <p class="intro">{tx().regIntro}</p>
    <p class="summary">{tx().regSummary(recognizedLines, allLines, groups.filter((g) => g.recognized).length)}</p>
    <ul class="groups">
      {#each groups as g (g.key)}
        {@const all = g.lines.every((l) => l.skip)}
        <li class="group" class:unknown={!g.recognized} class:off={all}>
          <div class="head">
            <button class="toggle" aria-expanded={g.open} title={g.open ? tx().showLess : tx().showMore} onclick={() => (g.open = !g.open)}>{g.open ? "▾" : "▸"}</button>
            <input type="checkbox" checked={!all} title={tx().regInclude} onchange={(e) => setGroupSkip(g, !e.currentTarget.checked)} />
            <select
              value={g.source === null ? "new" : String(g.source)}
              title={tx().regTarget}
              onchange={(e) => (g.source = e.currentTarget.value === "new" ? null : Number(e.currentTarget.value))}
            >
              <option value="new">{tx().regNewSource}</option>
              {#each sources as s (s.id)}<option value={String(s.id)}>{s.title}</option>{/each}
            </select>
            {#if g.source === null}
              <input class="title" bind:value={g.title} placeholder={tx().regTitlePlaceholder} />
            {/if}
            <span class="muted count">{tx().regCount(g.lines.length, people(g))}</span>
            {#if groups.length > 1}
              <select class="merge" value="" title={tx().regMergeTitle} onchange={(e) => mergeInto(g, Number(e.currentTarget.value))}>
                <option value="" disabled>{tx().regMerge}</option>
                {#each groups.filter((o) => o !== g) as o (o.key)}<option value={String(o.key)}>{groupName(o)}</option>{/each}
              </select>
            {/if}
          </div>
          {#if !g.recognized}<p class="muted hint">{tx().regUnknownHint}</p>{/if}
          {#if g.open}
            <table class="lines">
              <tbody>
                {#each g.lines as l, i (i)}
                  <tr class:off={l.skip}>
                    <td><input type="checkbox" checked={!l.skip} onchange={(e) => (l.skip = !e.currentTarget.checked)} /></td>
                    <td class="name">{l.name}</td>
                    <td class="text">
                      {#each l.text.split("\n") as row, k (k)}
                        <div class="row">{#if k}<button class="link split" title={tx().regSplitTitle} onclick={() => splitAt(g, l, k)}>✂</button>{/if}{row}</div>
                      {/each}
                      {#if previousOf(g, l)}<button class="link join" onclick={() => joinPrevious(g, l)}>{tx().regJoin}</button>{/if}
                    </td>
                    <td class="muted">{l.event_kind && l.event ? eventLabel(l.event_kind) : tx().personGeneral}{l.page ? ` · ${l.page}` : ""}</td>
                    <td>
                      <select value="" title={tx().regMoveTitle} onchange={(e) => moveLine(g, l, e.currentTarget.value)}>
                        <option value="" disabled>{tx().regMove}</option>
                        <option value="new">{tx().regMoveNew}</option>
                        {#each groups.filter((o) => o !== g) as o (o.key)}<option value={String(o.key)}>{groupName(o)}</option>{/each}
                      </select>
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
  {#if error}<p class="error">{error}</p>{/if}
  {#snippet footer()}
    <label class="remove"><input type="checkbox" bind:checked={remove} /> {tx().regRemove}</label>
    <button onclick={onclose}>{tx().regCancel}</button>
    <button class="primary" disabled={busy || !chosen.length} onclick={convert}>{tx().regConvert(chosen.length)}</button>
  {/snippet}
</Modal>

<style>
  .intro { margin: 0 0 0.4rem; }
  .summary { margin: 0 0 0.6rem; font-weight: 600; }
  .groups { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 0.5rem; max-height: 60vh; overflow: auto; }
  .group { border: 1px solid var(--border, rgb(0 0 0 / 0.15)); border-radius: 6px; padding: 0.4rem 0.5rem; }
  .group.unknown { border-style: dashed; }
  .group.off { opacity: 0.6; }
  .head { display: flex; gap: 0.4rem; align-items: center; flex-wrap: wrap; }
  .head select { max-width: 16rem; }
  .head .title { flex: 1; min-width: 12rem; }
  .toggle { border: none; background: transparent; padding: 0 0.2rem; cursor: pointer; }
  .count { white-space: nowrap; }
  .hint { margin: 0.3rem 0 0; font-size: 0.9em; }
  .lines { width: 100%; border-collapse: collapse; margin-top: 0.4rem; font-size: 0.92em; }
  .lines td { padding: 0.15rem 0.3rem; vertical-align: top; border-top: 1px solid var(--border, rgb(0 0 0 / 0.08)); }
  .lines .name { white-space: nowrap; }
  .lines .text { width: 50%; word-break: break-word; }
  .lines .row { position: relative; }
  .split { position: absolute; left: -1.1rem; font-size: 0.8em; opacity: 0.4; }
  .row:hover .split, .split:focus { opacity: 1; }
  .join { font-size: 0.85em; }
  .lines select { max-width: 10rem; }
  tr.off td { opacity: 0.5; }
  .remove { margin-right: auto; display: flex; gap: 0.3rem; align-items: center; }
  .muted { color: var(--muted); }
  .error { color: var(--danger, #c00); }
</style>
