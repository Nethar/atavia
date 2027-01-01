<script lang="ts">
  // Okno Údaje o rodokmenu: název, autor a další údaje (píše se rovnou do polí), zámek a heslo,
  // soubor s počty a zpráva o převodu. Zálohy a historie mají vlastní okno.
  import { invoke } from "@tauri-apps/api/core";
  import { onDestroy, onMount } from "svelte";
  import { trackSave } from "$lib/features/closing/closing.svelte";
  import ImportWarnings from "$lib/ImportWarnings.svelte";
  import { tx as passwordTx } from "$lib/features/password/texts";
  import LockToggle from "$lib/features/tree-lock/LockToggle.svelte";
  import { tx as nameTx } from "$lib/features/tree-name/texts";
  import { t } from "$lib/i18n";
  import { canSave, onLeave, treeEpoch } from "$lib/leave";
  import Modal from "$lib/Modal.svelte";
  import { treeFile } from "$lib/readOnly.svelte";
  import type { Edited, TreeOverview } from "$lib/types";
  import { errorText } from "$lib/util";

  type TreeInfo = { name: string; author: string; created: string; coworkers: string; note: string };

  let {
    tree,
    version,
    onedited,
    onname,
    onlock,
    onpassword,
    onerror,
    onclose,
  }: {
    tree: TreeOverview;
    /** Mění se po každé úpravě, aby se údaje načetly znovu. */
    version: number;
    onedited: (edited: Edited<unknown>) => void;
    /** Uložený název; prázdný, když ho rodokmen nemá. */
    onname: (name: string) => void;
    /** Rodokmen znovu načtený po změně zámku. */
    onlock: (tree: TreeOverview, message: string) => void;
    /** Otevřít okno Heslo k rodokmenu. */
    onpassword: () => void;
    onerror: (message: string) => void;
    onclose: () => void;
  } = $props();

  const FIELDS: { key: keyof TreeInfo; label: string; multiline?: boolean; placeholder?: string }[] = [
    { key: "name", get label() { return t().dialogs.infoName; }, get placeholder() { return t().dialogs.infoNamePlaceholder; } },
    { key: "author", get label() { return t().dialogs.infoAuthor; } },
    { key: "created", get label() { return t().dialogs.infoCreated; }, get placeholder() { return t().dialogs.infoCreatedPlaceholder; } },
    { key: "coworkers", get label() { return t().dialogs.infoCoworkers; }, multiline: true },
    { key: "note", get label() { return t().dialogs.infoNote; }, multiline: true },
  ];

  let draft = $state<TreeInfo | null>(null);
  /** Údaje naposledy načtené nebo uložené; jiné ve formuláři = neuložená změna. */
  let savedJson = "";
  const dirty = () => !!draft && JSON.stringify($state.snapshot(draft)) !== savedJson;

  $effect(() => {
    void version;
    invoke<TreeInfo>("tree_info")
      .then((i) => {
        onname(i.name);
        // rozepsané se nepřepíše
        if (dirty()) return;
        draft = i;
        savedJson = JSON.stringify($state.snapshot(draft));
      })
      .catch((e) => onerror(errorText(e)));
  });

  let hasPassword = $state<boolean | null>(null);
  invoke<{ protected: boolean }>("password_state")
    .then((s) => (hasPassword = s.protected))
    .catch(() => null);

  /** Rodokmen, jehož údaje okno ukazuje (po výměně rodokmenu se už neukládá). */
  const epoch = treeEpoch();
  let running: Promise<void> | null = null;

  /** Uloží rozepsané jako jeden krok Zpět; běží-li už ukládání, počká na něj a uloží i zbytek. */
  async function save(): Promise<void> {
    while (running) await running;
    if (!dirty() || treeFile.readOnly || !canSave(epoch)) return;
    running = send().finally(() => (running = null));
    await running;
  }

  async function send() {
    const sent = $state.snapshot(draft) as TreeInfo;
    try {
      const edited = await trackSave(
        () => ({ title: t().dialogs.treeInfoTitle, lines: [] }),
        () => invoke<Edited<null>>("set_tree_info", { info: sent }),
      );
      savedJson = JSON.stringify(sent);
      onname(sent.name.trim());
      onedited(edited as Edited<unknown>);
    } catch (e) {
      onerror(errorText(e));
    }
  }

  /** Esc, křížek, Zavřít i výměna rodokmenu: nejdřív uložit. */
  async function close() {
    await save();
    onclose();
  }

  onDestroy(() => void save());
  // zamčení rodokmenu z tohoto okna: rozepsané uložit, ale okno nechat otevřené
  onMount(() => onLeave(save));

  const counts = $derived(
    [
      [t().info.people, tree.stats.people],
      [t().info.families, tree.stats.families],
      [t().info.events, tree.stats.events],
      [t().info.media, tree.stats.media],
    ] as const,
  );
  const gedcom = $derived(!!tree.report?.format.startsWith("GEDCOM"));
</script>

<Modal title={t().dialogs.treeInfoTitle} onclose={close} keepOnLeave>
  <div class="tree-info">
    {#if draft}
      <form
        onsubmit={(e) => {
          e.preventDefault();
          void close();
        }}
        onchange={() => void save()}
      >
        {#each FIELDS as f (f.key)}
          <label>
            <span>{f.label}</span>
            {#if f.multiline}
              <textarea rows="2" bind:value={draft[f.key]} readonly={treeFile.readOnly}></textarea>
            {:else}
              <input bind:value={draft[f.key]} placeholder={treeFile.readOnly ? "" : (f.placeholder ?? "")} readonly={treeFile.readOnly} />
            {/if}
          </label>
          {#if f.key === "name"}<p class="small muted name-note">{nameTx().note}</p>{/if}
        {/each}
      </form>
    {/if}

    <section>
      <h3>{nameTx().protection}</h3>
      <LockToggle {tree} onchanged={onlock} {onerror} />
      {#if hasPassword !== null}
        <p class="password">
          <span>{hasPassword ? passwordTx().protectedNow : passwordTx().unprotectedNow}</span>
          <button onclick={async () => (await close(), onpassword())}>{hasPassword ? passwordTx().change : passwordTx().set}…</button>
        </p>
      {/if}
    </section>

    <section>
      <h3>{t().info.file}</h3>
      {#if tree.path}<p class="path">{tree.path}</p>{/if}
      <p class="muted">{#each counts as [label, n], i (label)}{#if i}{" · "}{/if}<span class="count">{label}: {n.toLocaleString()}</span>{/each}</p>
    </section>

    {#if tree.report}
      <section>
        <h3>{gedcom ? t().info.fromGedcom : t().info.fromLegacy}</h3>
        <p class="small">{(gedcom ? t().info.formatGedcom : t().info.formatLegacy)(tree.report.format, tree.report.saved_by ?? null)}</p>
        {#if tree.report.warnings.length}
          <details>
            <summary>{t().info.warnings(tree.report.warnings.length)}</summary>
            <div class="small"><ImportWarnings warnings={tree.report.warnings} /></div>
          </details>
        {:else}
          <p class="small">{t().info.noWarnings}</p>
        {/if}
      </section>
    {/if}
  </div>
  {#snippet footer()}
    <button onclick={close}>{t().common.close}</button>
  {/snippet}
</Modal>

<style>
  form { display: grid; gap: 0.5rem; }
  label { display: grid; grid-template-columns: 7.5rem 1fr; gap: 0.5rem; align-items: start; }
  label span { padding-top: 0.3rem; color: var(--muted); }
  textarea { resize: vertical; }
  section { margin-top: 1rem; padding-top: 0.8rem; border-top: 1px solid var(--border); }
  h3 { margin: 0 0 0.4rem; font-size: 0.95rem; }
  section p { margin: 0.3rem 0; }
  section :global(.lock-toggle) { margin: 0; }
  .password { display: flex; flex-wrap: wrap; align-items: center; gap: 0.4rem 0.75rem; margin-top: 0.7rem; }
  .path { overflow-wrap: anywhere; user-select: text; }
  .count { white-space: nowrap; }
  .small { font-size: 0.85rem; }
  .muted { color: var(--muted); }
  .name-note { margin: 0 0 0 8rem; }
</style>
