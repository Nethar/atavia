<script lang="ts">
  import { hoverPreview } from "$lib/features/media/hoverPreview";
  import { shownSurname } from "$lib/nameDisplay.svelte";
  // Možné duplicity v rodokmenu a sloučení dvou osob: seznam nabízených dvojic,
  // porovnání vedle sebe, volba rozdílných údajů a sloučení jako jeden krok Zpět.
  // Z karty osoby (`pickFor`) se nejdřív vybírá druhá osoba.
  import { invoke } from "@tauri-apps/api/core";
  import { t } from "$lib/i18n";
  import Modal from "$lib/Modal.svelte";
  import Panel from "$lib/Panel.svelte";
  import PersonPicker from "$lib/PersonPicker.svelte";
  import { displayName, lifespan } from "$lib/labels";
  import type { Edited, PersonRef } from "$lib/types";
  import type { FeatureProps } from "../types";
  import { imageUrl } from "../media/api";
  import { tx } from "./texts";
  import { errorText, listShowsIds } from "$lib/util";

  let { app, onclose, pickFor = null }: FeatureProps & { pickFor?: number | null } = $props();

  interface Pair {
    a: PersonRef;
    b: PersonRef;
    score: number;
    reasons: string[];
  }
  interface Fact {
    label: string;
    value: string;
  }
  interface Side {
    person: PersonRef;
    facts: Fact[];
  }
  interface Conflict {
    key: string;
    subject: string;
    label: string;
    this_value: string;
    other_value: string;
    this_media: number | null;
    other_media: number | null;
  }
  interface Preview {
    keep: Side;
    remove: Side;
    conflicts: Conflict[];
  }

  // přehled duplicit je v levém sloupci; výběr druhé osoby z karty v okně
  const Frame = $derived(pickFor === null ? Panel : Modal);
  // svelte-ignore state_referenced_locally
  let step = $state<"list" | "pick" | "compare">(pickFor !== null ? "pick" : "list");
  let pairs = $state<Pair[] | null>(null);
  let chosen = $state<number | null>(null);
  let keep = $state(0);
  let remove = $state(0);
  let preview = $state<Preview | null>(null);
  let choices = $state<Record<string, boolean>>({});
  let busy = $state(false);
  let error = $state("");

  const msg = (e: unknown) => errorText(e);
  const name = (p: PersonRef) => displayName(p);
  // ID odliší osoby stejného jména; ukazuje se, když je zapnuté v seznamu osob
  const showId = listShowsIds();
  const idents = $derived(new Map(showId ? app.people.map((p) => [p.id, p.ident]) : []));
  /** „ID 12“, nebo nic, když jsou ID vypnutá. */
  const idText = (p: PersonRef) => (idents.get(p.id) ? `${t().list.id} ${idents.get(p.id)}` : "");
  const pickName = $derived.by(() => {
    const p = app.people.find((x) => x.id === pickFor);
    return p ? [p.given, shownSurname(p)].filter(Boolean).join(" ") || t().common.noName : "";
  });

  async function load() {
    busy = true;
    error = "";
    try {
      pairs = await invoke<Pair[]>("find_duplicates");
    } catch (e) {
      error = msg(e);
    } finally {
      busy = false;
    }
  }
  // svelte-ignore state_referenced_locally
  if (pickFor === null) load();

  async function compare(k: number, r: number) {
    busy = true;
    error = "";
    try {
      preview = await invoke<Preview>("person_merge_preview", { keep: k, remove: r });
      keep = k;
      remove = r;
      choices = Object.fromEntries(preview.conflicts.map((c) => [c.key, false]));
      step = "compare";
    } catch (e) {
      error = msg(e);
    } finally {
      busy = false;
    }
  }

  async function notSame(a: number, b: number) {
    busy = true;
    error = "";
    try {
      const edited = await invoke<Edited<null>>("mark_not_duplicate", { a, b });
      app.applyEdited(edited as Edited<unknown>);
      app.notify(tx().markedNotSame);
      pairs = (pairs ?? []).filter((p) => !(p.a.id === a && p.b.id === b) && !(p.a.id === b && p.b.id === a));
      step = "list";
    } catch (e) {
      error = msg(e);
    } finally {
      busy = false;
    }
  }

  async function merge() {
    if (!preview) return;
    busy = true;
    error = "";
    try {
      const keptName = name(preview.keep.person);
      const edited = await invoke<Edited<null>>("merge_persons", { keep, remove, choices });
      app.applyEdited(edited as Edited<unknown>, keep);
      app.notify(tx().merged(keptName));
      if (pickFor !== null) {
        onclose();
        return;
      }
      preview = null;
      step = "list";
      await load();
    } catch (e) {
      error = msg(e);
    } finally {
      busy = false;
    }
  }

  function all(other: boolean) {
    if (preview) choices = Object.fromEntries(preview.conflicts.map((c) => [c.key, other]));
  }

  const groups = $derived(
    (preview?.conflicts ?? []).reduce<{ subject: string; items: Conflict[] }[]>((acc, c) => {
      const last = acc[acc.length - 1];
      if (last && last.subject === c.subject) last.items.push(c);
      else acc.push({ subject: c.subject, items: [c] });
      return acc;
    }, []),
  );
  /** Řádky porovnání: všechny popisky z obou stran v pořadí, jak přišly. */
  const rows = $derived.by(() => {
    if (!preview) return [];
    const labels: string[] = [];
    for (const f of [...preview.keep.facts, ...preview.remove.facts]) if (!labels.includes(f.label)) labels.push(f.label);
    const get = (s: Side, l: string) => s.facts.find((f) => f.label === l)?.value ?? "";
    return labels.map((l) => ({ label: l, keep: get(preview!.keep, l), remove: get(preview!.remove, l) }));
  });
</script>

<Frame
  title={step === "pick" ? tx().pickTitle(pickName) : step === "compare" ? tx().compareTitle : tx().title}
  {onclose}
  wide
>
  {#if step === "list"}
    {#if pairs === null}
      <p class="muted">{tx().searching}</p>
    {:else if !pairs.length}
      <p>{tx().none}</p>
    {:else}
      <p class="muted small">{tx().found(pairs.length)} {tx().hint}</p>
      <ul class="pairs">
        {#each pairs as p (`${p.a.id}-${p.b.id}`)}
          <li>
            <div class="who">
              {#each [p.a, p.b] as person (person.id)}
                <div>
                  <button class="link" onclick={() => app.go(person.id)} title={tx().showCard}>
                    <span class="sex {person.sex}"></span>{name(person)}
                  </button>
                  <div class="muted small">{[lifespan(person), idText(person)].filter(Boolean).join(" · ")}</div>
                </div>
              {/each}
            </div>
            <div class="small"><b>{tx().score}: {p.score} %</b> <span class="muted">{p.reasons.join(", ")}</span></div>
            <div class="actions">
              <button onclick={() => notSame(p.a.id, p.b.id)} disabled={busy} title={tx().notSameTitle}>{tx().notSame}</button>
              <button class="primary" onclick={() => compare(p.a.id, p.b.id)} disabled={busy}>{tx().compare}</button>
            </div>
          </li>
        {/each}
      </ul>
    {/if}
  {:else if step === "pick"}
    <p class="muted small">{tx().pickHint}</p>
    <PersonPicker people={app.people} exclude={pickFor !== null ? [pickFor] : []} bind:selected={chosen} onpick={(id) => compare(pickFor!, id)} {showId} />
  {:else if preview}
    <table class="compare">
      <thead>
        <tr>
          <th></th>
          <th>{tx().keepColumn}</th>
          <th>
            {tx().removeColumn}
            <button class="link" onclick={() => compare(remove, keep)} disabled={busy} title={tx().swapTitle}>{tx().swap}</button>
          </th>
        </tr>
        <tr class="who">
          <td></td>
          {#each [preview.keep.person, preview.remove.person] as person (person.id)}
            <td>
              {#if person.portrait !== null}<img src={imageUrl(person.portrait)} alt={tx().portrait} use:hoverPreview={imageUrl(person.portrait)} />{/if}
              <span class="sex {person.sex}"></span><b>{name(person)}</b>
              {#if idText(person)}<div class="muted small">{idText(person)}</div>{/if}
            </td>
          {/each}
        </tr>
      </thead>
      <tbody>
        {#each rows as r (r.label)}
          <tr>
            <td class="label">{r.label}</td>
            <td>{r.keep}</td>
            <td class:differs={r.keep && r.remove && r.keep !== r.remove}>{r.remove}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    <p class="muted small explain">{tx().explain}</p>
    {#if !preview.conflicts.length}
      <p>{tx().noConflicts}</p>
    {:else}
      <p class="muted small">
        {tx().conflictsIntro}
        <button class="link" onclick={() => all(false)}>{tx().allKeep}</button>
        <button class="link" onclick={() => all(true)}>{tx().allRemove}</button>
      </p>
      <div class="conflicts">
        {#each groups as g}
          {#if g.subject}<h3>{g.subject}</h3>{/if}
          {#each g.items as c (c.key)}
            <div class="conflict" data-key={c.key}>
              <span class="label">{c.label}</span>
              <label class="option" class:on={!choices[c.key]}>
                <input type="radio" name={c.key} checked={!choices[c.key]} onchange={() => (choices[c.key] = false)} />
                {#if c.this_media !== null}<img src={imageUrl(c.this_media)} alt={tx().portrait} use:hoverPreview={imageUrl(c.this_media)} />{:else}{c.this_value}{/if}
              </label>
              <label class="option" class:on={choices[c.key]}>
                <input type="radio" name={c.key} checked={choices[c.key]} onchange={() => (choices[c.key] = true)} />
                {#if c.other_media !== null}<img src={imageUrl(c.other_media)} alt={tx().portrait} use:hoverPreview={imageUrl(c.other_media)} />{:else}{c.other_value}{/if}
              </label>
            </div>
          {/each}
        {/each}
      </div>
    {/if}
  {/if}

  {#if error}<p class="error">{error}</p>{/if}

  {#snippet footer()}
    {#if step === "compare" && pickFor === null}
      <button onclick={() => (step = "list")}>{tx().back}</button>
      <button onclick={() => notSame(keep, remove)} disabled={busy} title={tx().notSameTitle}>{tx().notSame}</button>
    {/if}
    <span style="flex: 1"></span>
    <button onclick={onclose}>{step === "list" ? t().common.close : t().common.cancel}</button>
    {#if step === "pick"}
      <button class="primary" disabled={chosen === null || busy} onclick={() => compare(pickFor!, chosen!)}>{tx().next}</button>
    {:else if step === "compare"}
      <button class="primary" onclick={merge} disabled={busy}>{busy ? tx().merging : tx().merge}</button>
    {/if}
  {/snippet}
</Frame>

<style>
  p { margin: 0 0 0.75rem; }
  table { width: 100%; border-collapse: collapse; }
  th { text-align: left; font-weight: 500; font-size: 0.8rem; color: var(--muted); padding: 0.2rem 0.4rem; }
  td { padding: 0.35rem 0.4rem; border-top: 1px solid var(--border); vertical-align: top; }
  /* dvojice pod sebou, aby se vešly i do úzkého sloupce vlevo */
  .pairs { list-style: none; margin: 0; padding: 0; }
  .pairs li { display: flex; flex-direction: column; gap: 0.3rem; padding: 0.55rem 0.2rem; border-top: 1px solid var(--border); }
  .pairs .who { display: grid; grid-template-columns: 1fr 1fr; gap: 0.5rem; }
  .actions { display: flex; flex-wrap: wrap; gap: 0.3rem; justify-content: flex-end; }
  .actions button { font-size: 0.8rem; padding: 0.15rem 0.5rem; }
  .compare { margin-bottom: 0.75rem; }
  .compare .who td { border-top: none; }
  .compare .who img { width: 3.5rem; height: 4.3rem; object-fit: cover; border-radius: 0.25rem; display: block; margin-bottom: 0.3rem; }
  .compare td.label { color: var(--muted); font-size: 0.85rem; width: 9rem; }
  .compare td.differs { color: var(--accent); }
  .sex { display: inline-block; width: 0.5rem; height: 0.5rem; border-radius: 50%; background: var(--unknown); margin-right: 0.4rem; }
  .sex.Male { background: var(--male); }
  .sex.Female { background: var(--female); }
  .conflicts h3 { font-size: 0.9rem; margin: 0.9rem 0 0.3rem; }
  .conflict { display: grid; grid-template-columns: 9rem 1fr 1fr; gap: 0.5rem; align-items: stretch; margin-bottom: 0.35rem; }
  .conflict .label { color: var(--muted); font-size: 0.85rem; padding-top: 0.35rem; }
  .option {
    display: flex; gap: 0.4rem; align-items: center; padding: 0.3rem 0.5rem; border: 1px solid var(--border);
    border-radius: 0.35rem; cursor: pointer;
  }
  .option.on { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 8%, transparent); }
  .option img { width: 4.5rem; height: 5.5rem; object-fit: cover; border-radius: 0.25rem; }
  .link { border: none; background: transparent; color: var(--accent); padding: 0 0.3rem; font-size: inherit; text-align: left; }
  .explain { margin-top: 0.25rem; }
  .muted { color: var(--muted); }
  .small { font-size: 0.85rem; }
  .error { color: var(--danger); margin-top: 0.75rem; }
</style>
