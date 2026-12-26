<script lang="ts">
  // Kde jsou fotky a soubory uložené: oba stavy s výhodami a nevýhodami, přesun z rodokmenu
  // do složky na disku a zpátky.
  import { invoke } from "@tauri-apps/api/core";
  import { onMount, untrack } from "svelte";
  import { t } from "$lib/i18n";
  import Modal from "$lib/Modal.svelte";
  import type { Edited } from "$lib/types";
  import { shortPath } from "../folder-export/shortPath";
  import type { FeatureProps } from "../types";
  import { api, errorText, fileName, locateMissing, pickFolder, sizeLabel, sizeUnit, type FolderCheck, type MediaItem, type MediaPlaces, type OutPlan, type Shrunk } from "./api";
  import { tx } from "./placeTexts";
  import { sheet } from "./shrinkSheet";

  let { app, onclose, start = "places" }: FeatureProps & { start?: "places" | "in" } = $props();

  /** Menší prázdné místo v souboru za zmínku nestojí. */
  const MIN_FREE = 1_000_000;
  const DIRS = ["sources", "people", "shared", "other"] as const;

  let view = $state<"places" | "out" | "in">(untrack(() => start));
  let all = $state.raw<MediaItem[] | null>(null);
  let places = $state.raw<MediaPlaces | null>(null);
  let plan = $state.raw<OutPlan | null>(null);
  let dir = $state("");
  let check = $state.raw<FolderCheck | null>(null);
  let keep = $state(true);
  let working = $state(false);
  let result = $state.raw<Shrunk | null>(null);

  async function load() {
    try {
      [all, places] = await Promise.all([api.all(), api.places()]);
    } catch (e) {
      app.error(errorText(e));
      onclose();
    }
  }
  onMount(load);

  const isPortrait = (m: MediaItem) => m.portraits > 0 || m.kind === "portrait";
  const bytes = (items: MediaItem[]) => items.reduce((n, m) => n + (m.size ?? 0), 0);
  const inside = $derived((all ?? []).filter((m) => m.embedded));
  const outside = $derived((all ?? []).filter((m) => !m.embedded && !m.missing));
  const missing = $derived((all ?? []).filter((m) => m.missing));
  const portraits = $derived(inside.filter(isPortrait));
  const files = $derived(inside.filter((m) => !isPortrait(m)));
  const toMove = $derived(files.length + (keep ? 0 : portraits.length));
  const counts = $derived(keep ? plan?.keep : plan?.all);

  const rows = $derived.by(() => {
    const row = (label: string, before: number, after: number) => ({ label, before, after, on: true });
    if (view === "in") return [row(tx().rowFiles(outside.length), 0, bytes(outside)), ...(inside.length ? [row(tx().rowInside(inside.length), bytes(inside), bytes(inside))] : [])];
    return [
      ...(files.length ? [row(tx().rowFiles(files.length), bytes(files), 0)] : []),
      ...(portraits.length ? [row(tx().rowPortraits(portraits.length), bytes(portraits), keep ? bytes(portraits) : 0)] : []),
    ];
  });
  const free = $derived(places && places.free >= MIN_FREE ? places.free : 0);
  const unit = $derived(sizeUnit(places?.total ?? 0));
  const numbers = $derived(sheet(rows, free, places?.total ?? 0, unit.step));

  /** Složka, ve které soubor nebo složka leží. */
  const parent = (path: string) => path.replace(/[\\/]+$/, "").replace(/[\\/][^\\/]*$/, "");
  const beside = $derived(!!plan && parent(dir) === parent(plan.dir));

  async function setDir(path: string) {
    dir = path;
    check = null;
    if (path) check = await api.folderCheck(path);
  }

  async function openOut() {
    result = null;
    keep = true;
    try {
      plan = await api.outPlan();
      // další soubory patří k těm, které už ve složce jsou
      const known = places?.folder ? await api.folderCheck(places.folder) : null;
      await setDir(known?.state === "ours" ? places!.folder! : plan.dir);
      view = "out";
    } catch (e) {
      app.error(errorText(e));
    }
  }

  function openIn() {
    result = null;
    view = "in";
  }

  async function back() {
    result = null;
    await load();
    view = "places";
  }

  async function choose() {
    try {
      const path = await pickFolder(tx().chooseTitle, parent(dir));
      if (path) await setDir(path);
    } catch (e) {
      app.error(errorText(e));
    }
  }

  async function run(action: () => Promise<Edited<Shrunk>>) {
    if (working) return;
    working = true;
    try {
      if (result) await load();
      const edited = await action();
      app.applyEdited(edited as Edited<unknown>);
      result = edited.value;
      if (result.compact_error) app.error(tx().compactFailed(result.compact_error));
    } catch (e) {
      app.error(errorText(e));
    } finally {
      working = false;
    }
  }
  const moveOut = () => run(() => api.moveOut(dir, keep));
  const moveIn = () => run(() => api.moveIn());
  const left = $derived(result?.count ? (view === "out" ? toMove : outside.length) - result.count : 0);

  async function find() {
    if (await locateMissing(app)) await load();
  }

  const openFolder = (path: string) => invoke("folder_export_open", { dir: path }).catch((e) => app.error(errorText(e)));
  const names = $derived.by(() => {
    const list = missing.map((m) => fileName(m.linked_path ?? m.title));
    return list.length > 5 ? `${list.slice(0, 5).join(", ")} ${tx().inMore(list.length - 5)}` : list.join(", ");
  });
</script>

{#snippet column(title: string, note: string, items: MediaItem[], pros: string[], cons: string[], button: string, action: () => void, can: boolean, main: boolean, folder: string | null)}
  <section class:main>
    <h3>{title} {#if note}<span class="muted small">{note}</span>{/if}</h3>
    <p class="muted small">
      {items.length ? tx().here(items.length, sizeLabel(bytes(items))) : tx().none}
      {#if folder}<br /><button class="link" title={folder} onclick={() => openFolder(folder)}>{shortPath(folder)}</button>{/if}
    </p>
    <ul>
      {#each pros as text}<li><span class="pro" role="img" aria-label={tx().pro}>+</span><span>{text}</span></li>{/each}
      {#each cons as text}<li><span class="con" role="img" aria-label={tx().con}>−</span><span>{text}</span></li>{/each}
    </ul>
    <div><button onclick={action} disabled={!can}>{button}</button></div>
  </section>
{/snippet}

{#snippet sizes()}
  <table>
    <thead><tr><th>{tx().treeFile}</th><th>{tx().now}</th><th>{tx().then}</th></tr></thead>
    <tbody>
      {#each rows as r, i (r.label)}<tr><td>{r.label}</td><td>{unit.label(numbers.groups[i][0])}</td><td>{unit.label(numbers.groups[i][1])}</td></tr>{/each}
      {#if free}<tr><td>{tx().free}</td><td>{unit.label(numbers.free[0])}</td><td>{unit.label(0)}</td></tr>{/if}
      <tr><td>{tx().data}</td><td>{unit.label(numbers.rest[0])}</td><td>{unit.label(numbers.rest[1])}</td></tr>
    </tbody>
    <tfoot><tr><th scope="row">{tx().whole}</th><td>{unit.label(numbers.total[0])}</td><td>{unit.label(numbers.total[1])}</td></tr></tfoot>
  </table>
{/snippet}

{#snippet done(text: string, r: Shrunk)}
  <div class="box ok" role="status"><strong>{text}</strong><span>{tx().sizeChange(sizeLabel(r.before), sizeLabel(r.after))}</span></div>
  {#if left > 0}<p>{tx().left(left)}</p>{/if}
{/snippet}

{#if view === "places"}
  <Modal title={tx().title} {onclose} wide>
    {#if all && places}
      <div class="columns">
        {@render column(tx().inside, tx().recommended, inside, tx().insidePros, tx().insideCons, tx().toTree, openIn, outside.length + missing.length > 0, inside.length >= outside.length, null)}
        {@render column(tx().outside, "", outside, tx().outsidePros, tx().outsideCons, tx().toFolder, openOut, inside.length > 0, outside.length > inside.length, places.folder)}
      </div>
      <p class="muted small">{tx().newFiles}</p>
    {/if}
    {#snippet footer()}<button onclick={onclose}>{t().common.close}</button>{/snippet}
  </Modal>
{:else if view === "out"}
  <!-- během přesunu okno zavřít nejde, výsledek by nebylo kde ukázat -->
  <Modal title={tx().outTitle} onclose={() => !working && onclose()}>
    {#if result}
      {@render done(tx().outDone(result.count), result)}
      <p>{tx().carry(fileName(dir))}</p>
      <p class="muted small">{places?.backup ? tx().undoBackup : tx().undoOnly}</p>
    {:else}
      <h3>{tx().folder}</h3>
      <div class="folder">
        <code title={dir} data-testid="media-folder">{shortPath(dir)}</code>
        <button onclick={choose} disabled={working}>{tx().choose}</button>
      </div>
      {#if check?.state === "used"}
        <div class="box bad" role="alert">
          <span>{tx().used}</span>
          <button onclick={() => setDir(check!.subfolder)}>{tx().makeSub(fileName(check.subfolder))}</button>
        </div>
      {:else if check}
        <p class="muted small">{check.state === "ours" ? tx().ours : beside ? tx().beside : tx().elsewhere}</p>
      {/if}
      {#if places?.encrypted}<div class="box warn">{tx().password}</div>{/if}
      <h3>{tx().willSave(toMove)}</h3>
      <div class="dirs">
        {#each DIRS as key}
          {#if counts?.[key]}<div><span><strong>{tx().dirs[key]}</strong><br /><span class="muted small">{tx().dirHints[key]}</span></span><span>{counts[key]}</span></div>{/if}
        {/each}
      </div>
      {#if portraits.length}
        <label class="keep">
          <input type="checkbox" bind:checked={keep} disabled={working} />
          <span>{tx().keepPortraits(portraits.length, sizeLabel(bytes(portraits)))}<br /><span class="muted small">{tx().keepHint}</span></span>
        </label>
      {/if}
      {@render sizes()}
      <p class="muted small">{places?.backup ? tx().backupFirst : ""} {tx().checked}</p>
    {/if}
    {#snippet footer()}
      {#if result}
        <button onclick={() => openFolder(dir)}>{tx().openFolder}</button>
        {#if left > 0}<button onclick={moveOut} disabled={working}>{working ? tx().moving : tx().more}</button>{/if}
        <button class="primary" onclick={back} disabled={working}>{t().common.close}</button>
      {:else}
        <button onclick={back} disabled={working}>{t().common.cancel}</button>
        <button class="primary" onclick={moveOut} disabled={working || !toMove || !check || check.state === "used"}>{working ? tx().moving : tx().move}</button>
      {/if}
    {/snippet}
  </Modal>
{:else}
  <Modal title={tx().inTitle} onclose={() => !working && onclose()}>
    {#if result}
      {@render done(tx().inDone(result.count), result)}
      <p class="muted small">{tx().keepsDisk}</p>
    {:else if all && places}
      {#if outside.length}<p>{tx().inIntro(outside.length)}</p>{/if}
      {#if missing.length}
        <div class="box warn"><span>{tx().inMissing(missing.length, names)}</span><button onclick={find} disabled={working}>{tx().find}</button></div>
      {/if}
      {#if outside.length}
        {@render sizes()}
        <p class="muted small">{tx().keepsDisk}</p>
      {/if}
    {/if}
    {#snippet footer()}
      {#if result}
        {#if left > 0}<button onclick={moveIn} disabled={working}>{working ? tx().bringing : tx().more}</button>{/if}
        <button class="primary" onclick={back} disabled={working}>{t().common.close}</button>
      {:else}
        <button onclick={back} disabled={working}>{t().common.cancel}</button>
        <button class="primary" onclick={moveIn} disabled={working || !outside.length}>{working ? tx().bringing : tx().bring}</button>
      {/if}
    {/snippet}
  </Modal>
{/if}

<style>
  p { margin: 0 0 0.8rem; }
  h3 { margin: 0 0 0.3rem; font-size: 1em; }
  .muted { color: var(--muted); font-weight: normal; }
  .small { font-size: 0.85rem; }
  .columns { display: grid; grid-template-columns: repeat(auto-fit, minmax(18rem, 1fr)); gap: 0.9rem; margin-bottom: 0.8rem; }
  section { display: flex; flex-direction: column; padding: 0.9rem; border: 1px solid var(--border-strong); border-radius: var(--radius); }
  section.main { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 5%, var(--panel)); }
  ul { flex: 1; margin: 0 0 0.9rem; padding: 0; list-style: none; }
  li { display: flex; gap: 0.5rem; margin-bottom: 0.4rem; }
  .pro, .con { flex: none; width: 0.7rem; font-weight: 700; color: var(--ok); }
  .con { color: var(--danger); }
  .link { padding: 0; border: none; background: none; color: var(--accent); text-align: left; overflow-wrap: anywhere; }
  .folder { display: flex; gap: 0.5rem; align-items: center; margin-bottom: 0.3rem; }
  .folder code { flex: 1; min-width: 0; padding: 0.3rem 0.5rem; border: 1px solid var(--border); border-radius: var(--radius); overflow-wrap: anywhere; }
  .box { display: flex; flex-direction: column; gap: 0.5rem; align-items: flex-start; margin-bottom: 0.8rem; padding: 0.6rem 0.75rem; border-radius: var(--radius); }
  .box > span { overflow-wrap: anywhere; }
  .box.ok { background: var(--ok-bg); color: var(--ok); }
  .box.bad { background: var(--danger-bg); color: var(--danger-ink); }
  .box.warn { background: var(--warn-bg); color: var(--warn-ink); }
  .box button { color: var(--ink); }
  .dirs { margin-bottom: 0.8rem; padding: 0.2rem 0.75rem; border: 1px solid var(--border); border-radius: var(--radius); }
  .dirs > div { display: flex; justify-content: space-between; gap: 0.75rem; padding: 0.3rem 0; }
  .keep { display: flex; gap: 0.5rem; align-items: baseline; margin-bottom: 0.8rem; }
  table { width: 100%; margin: 0 0 0.8rem; border-collapse: collapse; }
  th, td { padding: 0.25rem 0 0.25rem 1rem; text-align: right; white-space: nowrap; font-variant-numeric: tabular-nums; }
  th:first-child, td:first-child { padding-left: 0; text-align: left; white-space: normal; }
  thead th { color: var(--muted); font-size: 0.85rem; font-weight: normal; }
  tfoot th, tfoot td { border-top: 1px solid var(--border); font-weight: 600; }
</style>
