<script lang="ts">
  // Převod jednoho vlastního údaje všech osob k události (kdo křtil, porodní bába, popis …).
  // Nejdřív ukáže, co se u koho stane; převod je jeden krok, který jde vrátit tlačítkem Zpět.
  import { invoke } from "@tauri-apps/api/core";
  import { t } from "$lib/i18n";
  import { detailLabel, eventLabel } from "$lib/labels";
  import { errorText } from "$lib/util";
  import Modal from "../../Modal.svelte";
  import type { Edited } from "../../types";
  import { MOVE_TARGETS, guessTarget, type CustomTarget, type MoveItem, type MoveReport } from "./customMove";
  import { tx } from "./texts";

  let {
    index,
    name,
    onmoved,
    onclose,
  }: {
    /** Číslo vlastního údaje (1–5). */
    index: number;
    /** Jeho název, jak je zapsaný v okně názvů (může být prázdný). */
    name: string;
    onmoved: (edited: Edited<MoveReport>) => void;
    onclose: () => void;
  } = $props();

  /** Tolik osob se v náhledu vypíše; ty, u kterých údaj zůstane, jsou první. */
  const SHOWN = 200;

  const key = (g: CustomTarget) => `${g.event}/${g.detail ?? ""}`;
  // svelte-ignore state_referenced_locally
  const guess = guessTarget(name);
  let selected = $state(guess ? key(guess) : "");
  const target = $derived.by((): CustomTarget | null => {
    if (!selected) return null;
    const [event, detail] = selected.split("/");
    return { event, detail: detail || null };
  });

  let report = $state<MoveReport | null>(null);
  let error = $state("");
  let busy = $state(false);

  $effect(() => {
    const wanted = target;
    report = null;
    error = "";
    if (!wanted) return;
    let current = true;
    invoke<MoveReport>("custom_move_preview", { index, target: wanted })
      .then((r) => current && (report = r))
      .catch((e) => current && (error = errorText(e)));
    return () => (current = false);
  });

  const count = (...status: MoveItem["status"][]) => report?.items.filter((i) => status.includes(i.status)).length ?? 0;
  const moving = $derived(count("move", "move_new_event"));
  const created = $derived(count("move_new_event"));
  const same = $derived(count("same"));
  const conflict = $derived(count("conflict"));
  const locked = $derived(count("locked"));
  const living = $derived(count("living"));
  const stays = (i: MoveItem) => i.status === "conflict" || i.status === "locked" || i.status === "living";
  const rows = $derived(report ? [...report.items.filter(stays), ...report.items.filter((i) => !stays(i))] : []);

  function note(i: MoveItem): string {
    switch (i.status) {
      case "conflict":
        return tx().move.noteConflict(i.current);
      case "locked":
        return tx().move.noteLocked;
      case "living":
        return tx().move.noteLiving;
      case "same":
        return tx().move.noteSame;
      case "move_new_event":
        return tx().move.noteNew;
      default:
        return "";
    }
  }

  async function move() {
    if (!target || busy) return;
    busy = true;
    error = "";
    try {
      onmoved(await invoke<Edited<MoveReport>>("move_custom_field", { index, target }));
    } catch (e) {
      error = errorText(e);
      busy = false;
    }
  }
</script>

<Modal title={tx().move.title} {onclose} wide>
  <div>
    <label class="to">
      <span>{tx().move.to(name || tx().customField(index))}</span>
      <select id="custom-move-target" bind:value={selected}>
        <option value="">{tx().move.choose}</option>
        {#each MOVE_TARGETS as g (g.event)}
          <optgroup label={eventLabel(g.event)}>
            {#each g.details as d (d)}<option value="{g.event}/{d}">{eventLabel(g.event)}: {detailLabel(d, g.event)}</option>{/each}
            <option value="{g.event}/">{eventLabel(g.event)}: {tx().move.description}</option>
          </optgroup>
        {/each}
      </select>
    </label>
    {#if report && target}
      {#if !report.items.length}
        <p>{tx().move.nobody}</p>
      {:else}
        <ul class="facts">
          <li><strong>{tx().move.moving(moving)}</strong>{#if created}&nbsp;{tx().move.created(created, eventLabel(target.event))}{/if}</li>
          {#if same}<li>{tx().move.same(same)}</li>{/if}
          {#if conflict}<li class="stay">{tx().move.conflict(conflict)}</li>{/if}
          {#if locked}<li class="stay">{tx().move.locked(locked)}</li>{/if}
          {#if living}<li class="stay">{tx().move.living(living)}</li>{/if}
          {#if report.empties_field && name}<li>{tx().move.empties}</li>{/if}
        </ul>
        <div class="list">
          <table>
            <tbody>
              {#each rows.slice(0, SHOWN) as i (i.person)}
                <tr class:stay={stays(i)}><td>{i.name || t().common.noName}</td><td>{i.value}</td><td class="note">{note(i)}</td></tr>
              {/each}
            </tbody>
          </table>
          {#if rows.length > SHOWN}<p class="note">{tx().move.more(rows.length - SHOWN)}</p>{/if}
        </div>
      {/if}
    {/if}
    {#if error}<p class="error">{error}</p>{/if}
  </div>
  {#snippet footer()}
    <button onclick={onclose}>{t().common.cancel}</button>
    <button class="primary" disabled={busy || moving + same === 0} onclick={move}>{tx().move.confirm}</button>
  {/snippet}
</Modal>

<style>
  .to { display: flex; flex-wrap: wrap; align-items: center; gap: 0.5rem; }
  .facts { margin: 0.75rem 0; padding-left: 1.2rem; font-size: 0.9rem; }
  .facts li { margin: 0.15rem 0; }
  .list { max-height: 40vh; overflow: auto; border: 1px solid var(--border); border-radius: 0.4rem; }
  table { width: 100%; border-collapse: collapse; font-size: 0.88rem; }
  td { padding: 0.25rem 0.6rem; border-bottom: 1px solid var(--border); vertical-align: top; }
  tr:last-child td { border-bottom: none; }
  .note { color: var(--muted); }
  .list p { margin: 0.4rem 0.6rem; font-size: 0.85rem; }
  .stay .note, .facts .stay { color: #9a6700; }
  .error { color: var(--danger); }
</style>
