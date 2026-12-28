<script lang="ts">
  import { tx } from "./texts";
  import { t } from "$lib/i18n";
  // Vložení vybraných souborů: druh, název, rok a způsob uložení (do rodokmenu, nebo odkazem).
  // U souboru, který už v rodokmenu je, to okno napíše a použije se ten dosavadní.
  import { untrack } from "svelte";
  import Modal from "$lib/Modal.svelte";
  import {
    api,
    extension,
    fileName,
    fitSide,
    isImagePath,
    kindLabel,
    prefs,
    sameKind,
    sameWhere,
    savePrefs,
    stem,
    type FileCheck,
    type NewMedia,
  } from "./api";
  import { isPreview } from "./photosDrop";
  import { chooseShrink } from "./shrink.svelte";

  let {
    paths,
    person = null,
    personName = null,
    defaultKind = null,
    photos = false,
    oninsert,
    onclose,
  }: {
    paths: string[];
    /** Osoba, ke které se vkládá (jinak jen do rodokmenu). */
    person?: number | null;
    personName?: string | null;
    /** Druh, který se nabídne všem souborům (jinak podle přípony). */
    defaultKind?: string | null;
    /** Soubory z aplikace Fotky na Macu: jsou dočasné, proto se vždy ukládají do rodokmenu. */
    photos?: boolean;
    oninsert: (files: NewMedia[]) => Promise<boolean>;
    onclose: () => void;
  } = $props();

  let link = $state(untrack(() => !photos) && prefs().link);
  let fit = $state(prefs().fit);
  let busy = $state(false);
  let files = $state<NewMedia[]>(
    untrack(() => paths).map((path) => ({
      path,
      kind: untrack(() => defaultKind) ?? (isImagePath(path) ? "photo" : "file"),
      title: stem(path),
      year: /\b(1[5-9]\d\d|20\d\d)\b/.exec(stem(path))?.[1] ?? "",
      comment: "",
      link: false,
    })),
  );

  /** Co se o souborech ví (podle cesty); `null`, dokud se neporovnají. */
  let checks = $state.raw<Map<string, FileCheck> | null>(null);
  let checking: Promise<void> = Promise.resolve();

  $effect(() => {
    const list = files.map((f) => f.path);
    let alive = true;
    checking = api.check(list, link, person).then(
      (found) => {
        if (alive) checks = new Map(found.map((c, i) => [list[i], c]));
      },
      // když porovnání selže, vloží se jako dřív (stejný soubor pozná i samo vložení)
      () => {
        if (alive) checks = new Map();
      },
    );
    return () => (alive = false);
  });

  const sameOf = (f: NewMedia) => checks?.get(f.path)?.same ?? null;

  /** Soubor, který se nepřidá: osoba (nebo rodokmen) ho už má, nebo je ve výběru dvakrát. */
  function skipped(f: NewMedia): boolean {
    const same = sameOf(f);
    if (same) return person === null || same.persons.some((p) => p.id === person);
    return checks?.get(f.path)?.repeats != null;
  }

  function note(f: NewMedia): string {
    const same = sameOf(f);
    if (!same) return checks?.get(f.path)?.repeats != null ? tx().sameRepeat : "";
    if (person === null) return tx().sameInTree(sameKind(same), sameWhere(same));
    return skipped(f) ? tx().sameHere(sameKind(same)) : tx().sameUsed(sameKind(same), sameWhere(same));
  }

  const inserted = $derived(files.filter((f) => !skipped(f)));

  async function insert() {
    if (!checks) {
      // rychlejší klik než porovnání: je-li co říct, okno to nejdřív ukáže
      busy = true;
      await checking;
      busy = false;
      if (files.some((f) => note(f))) return;
    }
    busy = true;
    savePrefs(photos ? { fit } : { link });
    const shrink = link ? [] : await chooseShrink(inserted.map((f) => f.path));
    const ok = await oninsert(inserted.map((f) => ({ ...f, link, shrink: shrink.includes(f.path), fit: photos && fit })));
    busy = false;
    if (ok) onclose();
  }
</script>

<Modal title={personName ? tx().insertToPerson(personName) : tx().insertToTree} {onclose} wide>
  <table>
    <thead><tr><th>{tx().file}</th><th>{tx().kind}</th><th>{tx().name}</th><th>{tx().year}</th></tr></thead>
    <tbody>
      {#each files as f, i (f.path)}
        {@const same = sameOf(f)}
        {@const text = note(f)}
        <tr class:known={text}>
          <td class="file" title={f.path}>{fileName(f.path)}</td>
          <td>
            {#if text}
              {kindLabel(same?.item.kind ?? f.kind)}
            {:else}
              <select bind:value={f.kind} aria-label={tx().kind}>
                {#each ["photo", "document", "file"] as k}<option value={k}>{kindLabel(k)}</option>{/each}
              </select>
            {/if}
          </td>
          {#if text}
            <!-- název a rok zůstanou, jaké už v rodokmenu jsou -->
            <td>{same?.item.title ?? ""}</td>
            <td>{same?.item.year ?? ""}</td>
          {:else}
            <td><input bind:value={f.title} aria-label={tx().name} /></td>
            <td><input class="year" bind:value={f.year} aria-label={tx().year} /></td>
          {/if}
          <td>
            {#if files.length > 1}
              <button class="icon" title={tx().dontInsert} onclick={() => files.splice(i, 1)}>✕</button>
            {/if}
          </td>
        </tr>
        {#if text}
          <tr class="note"><td colspan="5"><p class="same" role="status">{text}</p></td></tr>
        {/if}
      {/each}
    </tbody>
  </table>
  {#if files.some((f) => f.kind !== "file" && !isImagePath(f.path) && extension(f.path) !== "pdf")}
    <p class="muted small">{tx().notImages}</p>
  {/if}
  {#if files.some((f) => isPreview(f.path))}<p class="same" role="status">{tx().previewOnly}</p>{/if}
  {#if photos}
    <label class="fit"><input type="checkbox" bind:checked={fit} /> {tx().fitOption} <span class="muted">{tx().fitHint(fitSide)}</span></label>
  {:else}
    <fieldset>
      <label><input type="radio" bind:group={link} value={false} /> {tx().embedOption} <span class="muted">{tx().embedHint}</span></label>
      <label><input type="radio" bind:group={link} value={true} /> {tx().linkOption} <span class="muted">{tx().linkHint}</span></label>
    </fieldset>
  {/if}
  {#snippet footer()}
    {#if inserted.length}
      <button onclick={onclose}>{t().common.cancel}</button>
      <button class="primary" onclick={insert} disabled={busy}>
        {busy ? tx().inserting : inserted.length === 1 ? tx().insert : tx().insertN(inserted.length)}
      </button>
    {:else}
      <button class="primary" onclick={onclose}>{t().common.close}</button>
    {/if}
  {/snippet}
</Modal>

<style>
  table { width: 100%; border-collapse: collapse; }
  th { text-align: left; font-weight: 500; color: var(--muted); font-size: 0.8rem; padding: 0 0.3rem 0.3rem; }
  td { padding: 0.2rem 0.3rem; }
  td input { width: 100%; box-sizing: border-box; }
  .year { width: 5rem; }
  .file { max-width: 14rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  fieldset { border: none; padding: 0; margin: 1rem 0 0; display: flex; flex-direction: column; gap: 0.4rem; }
  .fit { display: block; margin-top: 1rem; }
  .known td { color: var(--muted); }
  .same {
    margin: 0 0 0.4rem; padding: 0.35rem 0.6rem; border-radius: 0.35rem; font-size: 0.85rem;
    border-left: 3px solid var(--accent); background: color-mix(in srgb, var(--accent) 10%, transparent);
  }
  .muted { color: var(--muted); }
  .small { font-size: 0.85rem; }
  .icon { border: none; background: transparent; color: var(--muted); }
</style>
