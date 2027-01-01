<script lang="ts">
  // Zálohy: seznam po dnech, v čem se liší od dnešního stavu, a obnovení. Zálohy z doby před
  // přejmenováním přidá k rodokmenu jádro; ostatní rodokmeny (smazané, kopie) se vyberou
  // nahoře v seznamu Rodokmen.
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { save } from "$lib/fileDialog";
  import { locale, t } from "$lib/i18n";
  import { switchTree } from "$lib/leave";
  import { fileName, recentFiles } from "$lib/recent";
  import { dayTitle } from "../history/history";
  import { sizeLabel } from "../media/api";
  import { isPortable } from "../portable/portable";
  import { tx as portableTx } from "../portable/texts";
  import { backupDate, byDay, type BackupInfo, type TreeBackups } from "./backups";
  import { diffError, diffText, type BackupDiff } from "./diff";
  import { tx } from "./texts";

  let {
    path,
    damaged = false,
    file,
    dir = $bindable(null),
    onrestored,
    onopen,
    onclose,
  }: {
    /** Otevřený (nebo nedostupný) rodokmen; null = žádný. */
    path: string | null;
    damaged?: boolean;
    /** Soubor zálohy otevřený přímo ze složky záloh: nabídne se jeho obnovení. */
    file?: string;
    /** Složka záloh vybraného rodokmenu. */
    dir?: string | null;
    onrestored: (path: string) => void;
    /** Otevřít místo zálohy `file` její současný rodokmen. */
    onopen?: (path: string) => void;
    onclose: () => void;
  } = $props();

  /** Zálohy všech rodokmenů; první je rodokmen `path`, i když žádnou zálohu nemá. */
  let trees = $state.raw<TreeBackups[]>([]);
  let chosen = $state(0);
  let loaded = $state(false);
  let error = $state("");
  let busy = $state(false);
  let confirming = $state<BackupInfo | null>(null);
  /** Záloha chráněná heslem čeká na zadání hesla; `to` = kam se obnovuje. */
  let askPassword = $state<{ backup: BackupInfo; to: string } | null>(null);
  let password = $state("");
  /** V čem se záloha liší od dnešního stavu, podle cesty zálohy. */
  let diffs = $state<Record<string, string>>({});

  const tree = $derived(trees.at(chosen));
  /** Poslední dvě části cesty (složka a soubor) stačí: začátek může být zapsaný jinak. */
  const tail = (p: string) => p.split(/[\\/]/).slice(-2).join("/").toLowerCase();
  const opened = $derived(file ? tree?.backups.find((b) => tail(b.path) === tail(file)) : undefined);
  const own = $derived(!!path && tree?.path === path);
  /** Porovnat jde jen s otevřeným rodokmenem. */
  const compares = $derived(own && !!tree?.exists && !damaged);

  const stem = (p: string) => fileName(p).replace(/\.[^.]+$/, "");

  onMount(() => {
    if (isPortable) return;
    const known = [...new Set([...(path ? [path] : []), ...recentFiles().map((f) => f.path)])];
    invoke<TreeBackups[]>("list_all_backups", { known })
      .then((all) => {
        const mine = path ? (all.find((x) => x.path === path) ?? { dir: "", name: stem(path), path, exists: true, folder: true, backups: [] }) : null;
        trees = mine ? [mine, ...all.filter((x) => x !== mine)] : all;
        if (file) chosen = Math.max(0, trees.findIndex((x) => x.backups.some((b) => tail(b.path) === tail(file))));
      })
      .catch((e) => (error = (e as { message?: string }).message ?? String(e)))
      .finally(() => (loaded = true));
  });

  $effect(() => {
    dir = tree?.dir || null;
  });

  $effect(() => {
    if (!compares || !tree) return;
    const list = tree.backups;
    let open = true;
    void (async () => {
      // jedna po druhé od nejnovější; po zavření okna se další nečte
      for (const b of list) {
        if (!open) return;
        const text = await invoke<BackupDiff>("backup_diff", { backup: b.path }).then(diffText, diffError);
        diffs[b.path] = text;
      }
    })();
    return () => (open = false);
  });

  const local = (created: string) => backupDate(created).toLocaleString(locale(), { dateStyle: "medium", timeStyle: "short" });
  const time = (created: string) => backupDate(created).toLocaleTimeString(locale(), { hour: "numeric", minute: "2-digit" });

  /** Kam obnovit: na původní místo, a když ho program nezná nebo není dostupné, zeptá se. */
  async function place(): Promise<string | null> {
    if (!tree) return null;
    // u zálohy otevřené přímo ze složky je tlačítko „jako nový soubor“, proto se ptá vždy
    if (tree.path && tree.folder && !(opened && !tree.exists)) return tree.path;
    // testy ovládání podstrčí cestu, okno systému se v nich ovládat nedá
    return (
      (window as unknown as { __treeSave?: string }).__treeSave ??
      (await save({
        title: tx().placeTitle,
        defaultPath: `${tree.name}.atavia`,
        filters: [{ name: t().app.filterAtavia, extensions: ["atavia"] }],
      }))
    );
  }

  /** Přepsat současný stav se ptá; kde žádný není nebo se ukazuje okno pro uložení, není na co. */
  function start(b: BackupInfo) {
    error = "";
    askPassword = null;
    if (tree?.exists && tree.folder && !damaged) confirming = b;
    else void restore(b);
  }

  async function restore(b: BackupInfo, pw: string | null = null, to: string | null = null) {
    if (busy) return;
    error = "";
    busy = true;
    try {
      to ??= await place();
      if (!to) return;
      const target = to;
      await switchTree(() => invoke("restore_backup", { backup: b.path, path: target, password: pw }));
      onrestored(target);
    } catch (e) {
      const err = e as { code?: string; message?: string };
      if ((err.code === "password_required" || err.code === "wrong_password") && to) {
        confirming = null;
        askPassword = { backup: b, to };
        if (err.code === "wrong_password") error = t().dialogs.wrongBackupPassword;
      } else {
        error = err.message ?? String(e);
      }
    } finally {
      busy = false;
    }
  }
</script>

<div data-help="zalohy">
  {#if isPortable}
    {#if damaged && path}<p>{portableTx().damaged(fileName(path))}</p>{/if}
    <p>{portableTx().noBackups}</p>
  {:else}
    {#if damaged && path}
      <p>{t().dialogs.damagedText(fileName(path))}</p>
    {:else}
      <p class="muted small">{t().dialogs.backupsHint}{#if compares}{" "}{tx().hint}{/if}</p>
    {/if}
    {#if opened}
      <div class="opened" role="alert">
        <strong>{tx().openedTitle}</strong>
        <p>{tx().openedText(tree?.name ?? "", local(opened.created))}{#if !tree?.exists}{" "}{tx().openedNoOriginal}{/if}</p>
        <div class="buttons">
          {#if tree?.exists && tree.path && onopen}
            <button class="primary" onclick={() => onopen(tree.path!)} disabled={busy}>{tx().openedCurrent}</button>
            <button onclick={() => start(opened)} disabled={busy}>{tx().openedReturn}</button>
          {:else}
            <button class="primary" onclick={() => start(opened)} disabled={busy}>{tx().openedRestore}</button>
            <button onclick={onclose} disabled={busy}>{t().common.cancel}</button>
          {/if}
        </div>
      </div>
    {/if}
    {#if trees.length > 1}
      <label class="tree">
        <span>{tx().tree}</span>
        <select
          bind:value={chosen}
          onchange={() => {
            confirming = askPassword = null;
            error = "";
          }}
        >
          {#each trees as x, i (x.dir + i)}
            <option value={i}>{x.backups.length ? tx().option(x.name, backupDate(x.backups[0].created).toLocaleDateString(locale())) : x.name}</option>
          {/each}
        </select>
      </label>
    {/if}
    {#if tree?.path && !own}<p class="muted small path">{tree.path}</p>{/if}
    {#if error}<p class="error-text">{error}</p>{/if}
    {#if loaded && !tree?.backups.length}
      <p class="muted">{tree ? t().dialogs.noBackups : tx().none}{#if trees.length > 1}{" "}{tx().renamed}{/if}</p>
    {/if}
    <div class="days">
      {#each byDay(tree?.backups ?? []) as day (day[0].path)}
        <h3>{dayTitle(backupDate(day[0].created), locale())}</h3>
        <ul class="list">
          {#each day as b (b.path)}
            <li>
              <span class="what">{time(b.created)}{#if b.before_restore}{" "}<span class="muted small">({b.label})</span>{/if}{#if b.former}{" "}<span class="muted small">{tx().former(b.former)}</span>{/if}
                {#if compares}<span class="diff">{diffs[b.path] ?? tx().comparing}</span>{/if}</span>
              <span class="muted small">{sizeLabel(b.size)}</span>
              <button onclick={() => start(b)} disabled={busy}>{t().dialogs.restore}</button>
            </li>
          {/each}
        </ul>
      {/each}
    </div>
    {#if askPassword}
      <form
        class="confirm"
        onsubmit={(e) => {
          e.preventDefault();
          restore(askPassword!.backup, password, askPassword!.to);
        }}
      >
        <p>{t().dialogs.backupPassword(local(askPassword.backup.created))}</p>
        <!-- svelte-ignore a11y_autofocus -->
        <input type="password" name="backup-password" bind:value={password} placeholder={t().app.password} autofocus />
        <button type="button" onclick={() => (askPassword = null)}>{t().common.cancel}</button>
        <button type="submit" class="primary" disabled={busy}>{t().dialogs.restore}</button>
      </form>
    {/if}
    {#if confirming}
      <div class="confirm">
        <p>{t().dialogs.restoreQuestion(local(confirming.created))}</p>
        <button onclick={() => (confirming = null)}>{t().common.no}</button>
        <button class="primary" onclick={() => restore(confirming!)} disabled={busy}>{t().dialogs.restore}</button>
      </div>
    {/if}
  {/if}
</div>

<style>
  p:first-child { margin-top: 0; }
  .muted { color: var(--muted); }
  .small { font-size: 0.85rem; }
  .error-text { color: var(--danger); }
  .tree { display: flex; align-items: center; gap: 0.6rem; margin: 0.6rem 0; }
  .tree select { flex: 1; min-width: 0; }
  .opened { margin: 0.6rem 0; padding: 0.7rem 0.9rem; border: 1px solid var(--warn-border); border-radius: var(--radius-lg); background: var(--warn-bg); color: var(--warn-ink); }
  .opened p { margin: 0.25rem 0 0.6rem; }
  .buttons { display: flex; flex-wrap: wrap; gap: 0.5rem; }
  .path { margin: 0 0 0.6rem; overflow-wrap: anywhere; }
  .days { max-height: 46vh; overflow-y: auto; padding-right: 0.75rem; }
  h3 { position: sticky; top: 0; z-index: 1; margin: 0; padding: 0.5rem 0 0.2rem; background: var(--panel); font-size: 0.95rem; }
  .list { list-style: none; padding: 0; margin: 0 0 0.4rem; }
  .list li { display: flex; align-items: center; gap: 0.75rem; padding: 0.3rem 0; border-bottom: 1px solid var(--border); }
  .what { flex: 1; }
  .diff { display: block; font-size: 0.85rem; color: var(--muted); }
  .confirm { margin-top: 0.75rem; padding: 0.6rem; border: 1px solid var(--accent); border-radius: 0.4rem; }
  .confirm p { margin: 0 0 0.5rem; }
</style>
