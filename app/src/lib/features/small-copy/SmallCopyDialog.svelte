<script lang="ts">
  // Uložit zmenšenou kopii: ukáže, kolik která skupina zabere teď a v kopii, a uloží ji.
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import CloseSave from "$lib/CloseSave.svelte";
  import Modal from "$lib/Modal.svelte";
  import WorkWindow from "$lib/WorkWindow.svelte";
  import { errorText } from "$lib/util";
  import { Work } from "$lib/work.svelte";
  import { sizeLabel, sizeUnit } from "../media/api";
  import { sheet } from "../media/shrinkSheet";
  import { chooseCopyPath, rememberCopy, today } from "../tree-copy/treeCopy";
  import type { FeatureProps } from "../types";
  import { tx } from "./texts";

  type Group = "photo" | "source" | "file";
  interface Plan {
    groups: { group: Group; count: number; before: number; after: number }[];
    data: number;
    linked: number;
  }

  let { app, onclose }: FeatureProps = $props();

  let plan = $state.raw<Plan | null>(null);
  /** Co v kopii bude; fotky jsou v ní vždy. */
  const kept = $state<Record<Group, boolean>>({ photo: true, source: true, file: true });
  let saved = $state("");
  let error = $state("");
  const work = new Work<"copy" | "shrink" | "write">("copy");

  onMount(async () => {
    try {
      plan = await invoke<Plan>("small_copy_plan");
    } catch (e) {
      error = errorText(e);
    }
  });

  const groups = $derived((plan?.groups ?? []).filter((g) => g.count));
  const total = $derived((plan?.data ?? 0) + groups.reduce((n, g) => n + g.before, 0));
  const unit = $derived(sizeUnit(total));
  const numbers = $derived(sheet(groups.map((g) => ({ before: g.before, after: kept[g.group] ? g.after : 0, on: true })), 0, total, unit.step));

  async function save() {
    if (!app.tree) return;
    error = "";
    try {
      const path = await chooseCopyPath(`${app.tree.name} ${tx().suffix}`, tx().saveTitle);
      if (!path) return;
      saved = "";
      const leave_out = groups.filter((g) => !kept[g.group]).map((g) => g.group);
      const copy = await work.run((track) =>
        invoke<{ path: string; size: number } | null>("save_small_copy", { path, leaveOut: leave_out, date: today(), ...track }),
      );
      if (copy) saved = tx().done(rememberCopy(copy.path), sizeLabel(copy.size));
    } catch (e) {
      error = errorText(e);
    }
  }
</script>

<div class="under" inert={!!work.progress}>
<Modal title={tx().title} {onclose}>
  <p>{tx().intro}</p>
  {#if plan}
    <table>
      <thead><tr><th></th><th>{tx().now}</th><th>{tx().inCopy}</th></tr></thead>
      <tbody>
        {#each groups as g, i (g.group)}
          <tr>
            <td>
              {#if g.group === "photo"}
                <span class="plain">{tx().photo} ({g.count})</span>
              {:else}
                <label><input type="checkbox" bind:checked={kept[g.group]} onchange={() => (saved = "")} /> {tx()[g.group]} ({g.count})</label>
              {/if}
            </td>
            <td>{unit.label(numbers.groups[i][0])}</td>
            <td>{unit.label(numbers.groups[i][1])}</td>
          </tr>
        {/each}
        <tr><td><span class="plain">{tx().data}</span></td><td>{unit.label(numbers.rest[0])}</td><td>{unit.label(numbers.rest[1])}</td></tr>
      </tbody>
      <tfoot>
        <tr><th scope="row">{tx().total}</th><td>{unit.label(numbers.total[0])}</td><td data-testid="small-copy-total">{unit.label(numbers.total[1])}</td></tr>
      </tfoot>
    </table>
    {#if groups.some((g) => g.group !== "photo")}<p class="muted">{tx().leftOut}</p>{/if}
    {#if plan.linked}<p class="muted">{tx().linked(plan.linked)}</p>{/if}
    <!-- místo pro výsledek, ať se tlačítka po uložení neposunou -->
    <p class="ok" role="status">{saved || "\u00a0"}</p>
  {:else if !error}
    <p role="status">{tx().measuring}</p>
    <progress></progress>
  {/if}
  {#if error}<p class="error-text">{error}</p>{/if}
  {#snippet footer()}
    <CloseSave done={!!saved} save={tx().save} onsave={save} {onclose} disabled={!plan || !!work.progress} />
  {/snippet}
</Modal>
</div>
<WorkWindow {work} title={tx().title} steps={tx().steps} cancelLabel={tx().cancelWork} />

<style>
  .under { display: contents; }
  p { margin: 0 0 0.8rem; }
  table { width: 100%; margin: 0 0 0.8rem; border-collapse: collapse; }
  th, td { padding: 0.3rem 0 0.3rem 1rem; text-align: right; vertical-align: top; white-space: nowrap; font-variant-numeric: tabular-nums; }
  th:first-child, td:first-child { padding-left: 0; text-align: left; white-space: normal; }
  thead th { color: var(--muted); font-size: 0.85rem; font-weight: normal; }
  tfoot th, tfoot td { border-top: 1px solid var(--border); font-weight: 600; }
  label { display: flex; gap: 0.5rem; align-items: baseline; }
  .plain { padding-left: 1.6rem; }
  .muted { color: var(--muted); }
  .ok { color: var(--ok, inherit); overflow-wrap: anywhere; }
  .error-text { color: var(--danger); }
  progress { width: 100%; }
</style>
