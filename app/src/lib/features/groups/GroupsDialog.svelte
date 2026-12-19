<script lang="ts">
  import { shownSurname } from "$lib/nameDisplay.svelte";
  import { t } from "$lib/i18n";
  import { tx } from "./texts";
  import { tx as stx } from "../search/texts";
  // Správce skupin (v Ancestry 1 „Správce skupin“, „Naplnit skupinu“ a „Hromadné vyplňování“).
  // Každá změna je krok historie, jde tedy vrátit tlačítkem Zpět.
  import { invoke } from "@tauri-apps/api/core";
  import Modal from "$lib/Modal.svelte";
  import { lifespan } from "$lib/labels";
  import type { Edited, PersonSummary } from "$lib/types";
  import type { FeatureProps } from "../types";
  import {
    EXPANDS,
    FILL_FIELDS,
    errorText,
    fold,
    type FillField,
    type FillReport,
    type GroupFill,
    type GroupInfo,
  } from "../search/api";
  import { announceDeleted } from "$lib/deleted.svelte";
  import { listFilter } from "./state.svelte";

  let { app, onclose }: FeatureProps = $props();

  let groups = $state<GroupInfo[]>([]);
  let current = $state<number | null>(typeof listFilter.value === "number" ? listFilter.value : null);
  let members = $state<Set<number>>(new Set());
  let error = $state("");
  let info = $state("");
  let newName = $state("");
  let naming = $state<null | "rename" | "copy">(null);
  let nameInput = $state("");
  let query = $state("");
  let onlyMembers = $state(false);
  let surnameStart = $state("");
  let fillField = $state<FillField>("birth_place");
  let fillValue = $state("");
  let fillTarget = $state<"group" | "all">("group");

  const group = $derived(groups.find((g) => g.id === current) ?? null);

  async function reload() {
    try {
      groups = await invoke<GroupInfo[]>("list_groups");
      if (current !== null && !groups.some((g) => g.id === current)) current = null;
      if (current === null && groups.length) current = groups[0].id;
      members = new Set(current === null ? [] : await invoke<number[]>("group_members", { id: current }));
    } catch (e) {
      error = errorText(e);
    }
  }
  reload();

  /** Provede úpravu v jádře, promítne ji do okna a obnoví seznamy. */
  /** `deleted`: co se mazáním ztratí (ukáže se v oznámení s tlačítkem Zpět). */
  async function run<T>(cmd: string, args: Record<string, unknown>, deleted?: string): Promise<T | undefined> {
    error = "";
    info = "";
    try {
      const edited = await invoke<Edited<T>>(cmd, args);
      app.applyEdited(edited as Edited<unknown>);
      if (deleted) announceDeleted(deleted, edited);
      await reload();
      return edited.value;
    } catch (e) {
      error = errorText(e);
      return undefined;
    }
  }

  async function create() {
    const id = await run<number>("create_group", { name: newName });
    if (id !== undefined) {
      newName = "";
      current = id;
      await reload();
    }
  }

  async function saveName() {
    if (current === null) return;
    if (naming === "rename") {
      if ((await run("rename_group", { id: current, name: nameInput })) !== undefined) naming = null;
    } else if (naming === "copy") {
      const id = await run<number>("copy_group", { id: current, name: nameInput });
      if (id !== undefined) {
        naming = null;
        current = id;
        await reload();
      }
    }
  }

  async function fill(how: GroupFill) {
    if (current === null) return;
    const count = await run<number>("fill_group", { id: current, how });
    if (count !== undefined) info = tx().memberCount(count);
  }

  async function setLocked(locked: boolean) {
    if (current === null) return;
    const n = await run<number>("set_group_locked", { id: current, locked });
    if (n !== undefined) info = locked ? tx().lockedCount(n) : tx().unlockedCount(n);
  }

  async function fillFieldNow() {
    const r = await run<FillReport>("fill_field", {
      group: fillTarget === "all" ? null : current,
      field: fillField,
      value: fillValue,
    });
    if (!r) return;
    const parts = [tx().changed(r.changed)];
    if (r.skipped_locked) parts.push(tx().skippedLocked(r.skipped_locked));
    if (r.skipped_living) parts.push(tx().skippedLiving(r.skipped_living));
    info = parts.join(" ");
  }

  async function toggle(person: number, member: boolean) {
    if (current === null) return;
    await run("set_group_member", { id: current, person, member });
  }

  const name = (p: PersonSummary) => [shownSurname(p), p.given].filter(Boolean).join(" ") || t().common.noName;

  const people = $derived.by(() => {
    const q = fold(query.trim());
    return app.people
      .filter((p) => !onlyMembers || members.has(p.id))
      .filter((p) => !q || fold(`${p.given} ${p.surname} ${p.birth_surname} ${p.birth ?? ""}`).includes(q))
      .slice(0, 500);
  });
  const fillLabel = $derived(stx().fillLower[fillField] ?? fillField);
</script>

<Modal title={tx().title} {onclose} wide>
  <div class="layout">
    <div class="groups">
      <ul aria-label={tx().groups}>
        {#each groups as g (g.id)}
          <li>
            <button class:active={g.id === current} onclick={() => ((current = g.id), (naming = null), reload())}>
              <span>{g.name}</span>
              <span class="muted small">{g.members}{#if g.locked} · 🔒 {g.locked}{/if}</span>
            </button>
          </li>
        {:else}
          <li class="muted small empty">{tx().noGroups}</li>
        {/each}
      </ul>
      <form
        class="new"
        onsubmit={(e) => {
          e.preventDefault();
          create();
        }}
      >
        <input bind:value={newName} placeholder={tx().newName} aria-label={tx().newName} />
        <button type="submit" disabled={!newName.trim()}>{tx().create}</button>
      </form>
    </div>

    <div class="detail">
      {#if group}
        {#if naming}
          <form
            class="row"
            onsubmit={(e) => {
              e.preventDefault();
              saveName();
            }}
          >
            <!-- svelte-ignore a11y_autofocus -->
            <input bind:value={nameInput} aria-label={naming === "rename" ? tx().renameLabel : tx().copyLabel} autofocus />
            <button type="submit" class="primary">{naming === "rename" ? tx().rename : tx().copyConfirm}</button>
            <button type="button" onclick={() => (naming = null)}>{t().common.cancel}</button>
          </form>
        {:else}
          <div class="row">
            <h3>{group.name}</h3>
            <span class="muted small">{tx().members(group.members)}</span>
            <span class="spacer"></span>
            <button onclick={() => ((naming = "rename"), (nameInput = group.name))}>{tx().rename}</button>
            <button onclick={() => ((naming = "copy"), (nameInput = tx().copyName(group.name)))}>{tx().copy}</button>
            <button disabled={!group.members} onclick={() => run("clear_group", { id: group.id }, tx().membersOf(group.name))}>{tx().clear}</button>
            <button onclick={() => run("delete_group", { id: group.id }, group.name)}>{tx().delete}</button>
          </div>
        {/if}

        <details open>
          <summary>{tx().fillTitle}</summary>
          <div class="row wrap">
            <button onclick={() => fill("men")}>{tx().allMen}</button>
            <button onclick={() => fill("women")}>{tx().allWomen}</button>
            <form
              class="inline"
              onsubmit={(e) => {
                e.preventDefault();
                fill({ surname_starts: surnameStart });
              }}
            >
              <input bind:value={surnameStart} placeholder={tx().surnameStarts} aria-label={tx().surnameStartsLabel} />
              <button type="submit" disabled={!surnameStart.trim()}>{tx().addSurname}</button>
            </form>
          </div>
          <div class="row wrap">
            <span class="muted small">{tx().addRelatives}</span>
            {#each EXPANDS as how}
              <button disabled={!group.members} onclick={() => fill({ relatives: how })}>{stx().expands[how]}</button>
            {/each}
            <button onclick={() => fill("invert")} title={tx().invertTitle}>{tx().invert}</button>
          </div>
        </details>

        <details>
          <summary>{tx().fieldTitle}</summary>
          <form
            class="row wrap"
            onsubmit={(e) => {
              e.preventDefault();
              fillFieldNow();
            }}
          >
            <select bind:value={fillField} aria-label={tx().field}>
              {#each FILL_FIELDS as f}<option value={f}>{stx().fill[f]}</option>{/each}
            </select>
            <input bind:value={fillValue} placeholder={tx().fieldText} aria-label={tx().fieldTextLabel} list={fillField.endsWith("place") || fillField === "residence" ? "places" : `sg-attr-${fillField}`} />
            <select bind:value={fillTarget} aria-label={tx().target}>
              <option value="group">{tx().targetGroup}</option>
              <option value="all">{tx().targetAll}</option>
            </select>
            <button type="submit" disabled={!fillValue.trim()}>{tx().fillButton}</button>
          </form>
          <p class="muted small">
            {tx().fillHint(fillLabel, fillValue, fillTarget === "all")}
          </p>
        </details>

        <details>
          <summary>{tx().lockTitle}</summary>
          <div class="row">
            <button onclick={() => setLocked(true)} disabled={!group.members}>{tx().lockAll}</button>
            <button onclick={() => setLocked(false)} disabled={!group.locked}>{tx().unlockAll}</button>
          </div>
        </details>

        {#if error}<p class="error">{error}</p>{/if}
        {#if info}<p class="info">{info}</p>{/if}

        <div class="row">
          <input class="grow" type="search" bind:value={query} placeholder={tx().searchPerson} aria-label={tx().searchPersonLabel} />
          <label class="small"><input type="checkbox" bind:checked={onlyMembers} /> {tx().onlyMembers}</label>
        </div>
        <ul class="people" aria-label={tx().people}>
          {#each people as p (p.id)}
            <li>
              <label>
                <input type="checkbox" checked={members.has(p.id)} onchange={(e) => toggle(p.id, e.currentTarget.checked)} />
                <span class="sex {p.sex}"></span>
                <span>{name(p)}</span>
                <span class="muted small">{lifespan(p)}</span>
              </label>
            </li>
          {:else}
            <li class="muted small empty">{tx().nobody}</li>
          {/each}
        </ul>
      {:else}
        <p class="muted">{tx().intro}</p>
        {#if error}<p class="error">{error}</p>{/if}
      {/if}
    </div>
  </div>
  {#snippet footer()}
    <button onclick={onclose}>{t().common.close}</button>
  {/snippet}
</Modal>

<style>
  .layout { display: grid; grid-template-columns: 14rem 1fr; gap: 1rem; min-height: 24rem; }
  .groups { display: flex; flex-direction: column; gap: 0.5rem; }
  ul { list-style: none; margin: 0; padding: 0; overflow-y: auto; border: 1px solid var(--border); border-radius: 0.4rem; }
  .groups ul { flex: 1; max-height: 26rem; }
  .groups li button {
    width: 100%; text-align: left; border: none; border-radius: 0; background: transparent;
    display: flex; justify-content: space-between; gap: 0.5rem; padding: 0.35rem 0.6rem;
  }
  .groups li button:hover { background: color-mix(in srgb, var(--accent) 8%, transparent); }
  .groups li button.active { background: color-mix(in srgb, var(--accent) 20%, transparent); }
  .empty { padding: 0.5rem; }
  .new { display: flex; gap: 0.3rem; }
  .new input { flex: 1; min-width: 0; }
  .detail { display: flex; flex-direction: column; gap: 0.5rem; min-width: 0; }
  .row { display: flex; gap: 0.4rem; align-items: center; }
  .row.wrap { flex-wrap: wrap; margin: 0.4rem 0; }
  .inline { display: inline-flex; gap: 0.3rem; }
  .spacer { flex: 1; }
  .grow { flex: 1; }
  h3 { margin: 0; font-size: 1rem; }
  details { border: 1px solid var(--border); border-radius: 0.4rem; padding: 0.3rem 0.6rem; }
  summary { cursor: pointer; font-size: 0.9rem; }
  .people { max-height: 16rem; }
  .people label { display: grid; grid-template-columns: auto 0.6rem auto 1fr; gap: 0.5rem; align-items: center; padding: 0.25rem 0.6rem; }
  .people .muted { justify-self: end; }
  .sex { width: 0.5rem; height: 0.5rem; border-radius: 50%; background: var(--unknown); }
  .sex.Male { background: var(--male); }
  .sex.Female { background: var(--female); }
  .muted { color: var(--muted); }
  .small { font-size: 0.85rem; }
  .error { color: var(--danger); margin: 0; }
  .info { color: var(--ok); margin: 0; font-size: 0.9rem; }
</style>
