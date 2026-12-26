<script lang="ts">
  // „Nechat jen výřezy“ v celém rodokmenu: seznam zápisů, u kterých se celá strana odebere nebo
  // se z ní výřez vystřihne. Ukáže předem, co se smaže úplně a co zůstane jinde.
  import { onDestroy, onMount } from "svelte";
  import { t } from "$lib/i18n";
  import Modal from "$lib/Modal.svelte";
  import type { Edited } from "$lib/types";
  import type { FeatureProps } from "../types";
  import type { ImageUse } from "../merge-trees/images";
  import RecordThumb from "../sources/RecordThumb.svelte";
  import { api, errorText, imageUrl, sizeLabel } from "./api";
  import { hoverPreview } from "./hoverPreview";
  import { freed, orderOf, staysAt, type CropImage, type CropOrder, type CropPlan, type CropRecord, type Kept } from "./cropOnly";
  import { cx } from "./cropOnlyTexts";

  let { app, onclose }: FeatureProps = $props();

  let plan = $state.raw<CropPlan | null>(null);
  /** Vybrané zápisy; jisté jsou zaškrtnuté předem. */
  let picked = $state<Record<number, boolean>>({});
  let kept = $state<Kept>({});
  let working = $state(false);
  let alive = true;
  onDestroy(() => (alive = false));

  onMount(async () => {
    try {
      const found = await api.cropPlan();
      if (!alive) return;
      plan = found;
      picked = Object.fromEntries(found.records.map((r) => [r.record, r.way !== "unsure"]));
    } catch (e) {
      if (!alive) return;
      app.error(errorText(e));
      onclose();
    }
  });

  const records = $derived(plan?.records ?? []);
  const groups = $derived((["keep", "cut", "unsure"] as const).map((way) => ({ way, list: records.filter((r) => r.way === way) })).filter((g) => g.list.length));
  const orders = $derived(records.flatMap((r) => (picked[r.record] ? (orderOf(r, kept) ?? []) : [])) as CropOrder[]);
  /** Co jde zaškrtnout: u nejistých zápisů až po výběru obrázku. */
  const ready = $derived(records.filter((r) => orderOf(r, kept)));
  const saved = $derived(freed(records, orders));

  function pickAll(on: boolean) {
    picked = Object.fromEntries(records.map((r) => [r.record, on && !!orderOf(r, kept)]));
  }
  function toggle(r: CropRecord, media: number) {
    const now = kept[r.record] ?? [];
    kept[r.record] = now.includes(media) ? now.filter((m) => m !== media) : [...now, media];
    picked[r.record] = orderOf(r, kept) !== null;
  }
  const who = (u: ImageUse) => [u.name, u.what].filter(Boolean).join(", ");
  const uses = (list: ImageUse[]) => [...new Set(list.map(who))];
  const book = (r: CropRecord) => [r.uses[0]?.book, r.uses[0]?.page].filter(Boolean).join(", ");
  /** Snímky, které u zápisu skončí. */
  const going = (r: CropRecord): CropImage[] => {
    const o = orderOf(r, kept);
    return o ? r.images.filter((i) => o.remove.includes(i.media) || o.cut.includes(i.media)) : [];
  };
  const others = (r: CropRecord): CropOrder[] => {
    const own = orderOf(r, kept);
    return own && !picked[r.record] ? [...orders, own] : orders;
  };

  async function run() {
    working = true;
    try {
      const edited = await api.keepCrops(orders);
      app.applyEdited(edited as Edited<unknown>);
      const { count, before, after, compact_error } = edited.value;
      const left = orders.length - count;
      app.notify(
        [cx().done(count), compact_error ? cx().notFreed : before > after && cx().freed(sizeLabel(before - after), sizeLabel(after)), left > 0 && cx().left(left)]
          .filter(Boolean)
          .join(" "),
      );
      onclose();
    } catch (e) {
      app.error(errorText(e));
      working = false;
    }
  }
</script>

<Modal title={cx().title} onclose={() => !working && onclose()} wide>
  {#if !plan}
    <p role="status">{cx().loading}</p>
  {:else}
    {#if records.length}
      <p>{cx().intro}</p>
      <div class="all">
        <label>
          <input
            type="checkbox"
            disabled={working || !ready.length}
            checked={!!orders.length && orders.length === ready.length}
            indeterminate={orders.length > 0 && orders.length < ready.length}
            onchange={(e) => pickAll(e.currentTarget.checked)}
          />
          {cx().all}
        </label>
        <span class="muted" role="status">{cx().picked(orders.length, records.length)}{#if saved}&ensp;{cx().willFree(sizeLabel(saved))}{/if}</span>
      </div>
    {:else}
      <p>{cx().nothing}</p>
    {/if}
    {#each groups as g (g.way)}
      <h3>{cx()[g.way](g.list.length)}</h3>
      {#if g.way === "unsure"}<p class="muted hint">{cx().unsureHint}</p>{/if}
      {#each g.list as r (r.record)}
        <div class="record" class:on={picked[r.record]}>
          <input type="checkbox" bind:checked={picked[r.record]} disabled={working || !orderOf(r, kept)} aria-label={uses(r.uses).join("; ")} />
          <div class="images">
            {#each r.images.filter((i) => i.shown) as i (i.media)}
              {#if r.way === "unsure"}
                <button type="button" class="pick" class:kept={kept[r.record]?.includes(i.media)} aria-pressed={!!kept[r.record]?.includes(i.media)} title={cx().stay} aria-label="{cx().stay}: {i.title}" disabled={working} onclick={() => toggle(r, i.media)}>
                  <img src={imageUrl(i.media)} alt="" use:hoverPreview={imageUrl(i.media)} />
                </button>
              {:else if i.role === "page"}
                <span class="page" class:gone={r.way === "keep"} title={cx().page}><img src={imageUrl(i.media)} alt={cx().page} use:hoverPreview={imageUrl(i.media)} /></span>
                {#if r.way === "cut" && i.frame}<span aria-hidden="true">→</span><RecordThumb media={i.media} frames={[i.frame]} width={6.5} height={2} alt={cx().crop} />{/if}
              {:else if i.role === "crop"}
                <img class="crop" src={imageUrl(i.media)} alt={cx().crop} title={cx().crop} use:hoverPreview={imageUrl(i.media)} />
              {/if}
            {/each}
          </div>
          <div class="text">
            {#each uses(r.uses) as u, n}{#if n}<span>{u}</span>{:else}<b>{u}</b>{/if}{/each}
            <span class="muted">{book(r)}</span>
          </div>
          <div class="text">
            {#each going(r) as i (i.media)}
              {@const stay = uses(staysAt(i, others(r)))}
              {#if stay.length}
                <span>{cx().stays}</span>
                {#each stay as u}<span class="muted">{u}</span>{/each}
              {:else}
                <span>{i.linked ? cx().linked : cx().deleted(sizeLabel(i.size).replace(" ", "\u00a0"))}</span>
              {/if}
            {/each}
          </div>
        </div>
      {/each}
    {/each}
    {#if plan.pages_only.length}
      <details>
        <summary>{cx().pagesOnly(plan.pages_only.length)}</summary>
        <ul>{#each plan.pages_only as u}<li>{who(u)} <span class="muted">{[u.book, u.page].filter(Boolean).join(", ")}</span></li>{/each}</ul>
      </details>
    {/if}
    {#if plan.locked}<p class="muted">{cx().locked(plan.locked)}</p>{/if}
    {#if records.length}<p class="muted">{plan.backup ? cx().backupFirst : cx().undoFirst}</p>{/if}
  {/if}
  {#snippet footer()}
    {#if plan && !records.length}
      <button class="primary" onclick={onclose}>{t().common.close}</button>
    {:else}
      <button onclick={onclose} disabled={working}>{t().common.cancel}</button>
      <button class="primary" onclick={run} disabled={working || !orders.length}>{working ? cx().working : cx().run(orders.length)}</button>
    {/if}
  {/snippet}
</Modal>

<style>
  p { margin: 0 0 0.6rem; }
  h3 { font-size: 0.9rem; margin: 0.9rem 0 0.35rem; }
  .all { display: flex; flex-wrap: wrap; gap: 0.3rem 1rem; }
  .all label { display: flex; gap: 0.5rem; align-items: center; }
  .record {
    display: grid; grid-template-columns: auto 13.5rem 1fr 13rem; gap: 0.7rem; align-items: start; padding: 0.45rem 0.5rem; margin-bottom: 0.35rem;
    border: 1px solid var(--border); border-radius: 0.35rem; font-size: 0.9rem; content-visibility: auto; contain-intrinsic-size: auto 4.5rem;
  }
  .record.on { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 8%, transparent); }
  .images { display: flex; flex-wrap: wrap; gap: 0.4rem; align-items: center; }
  .images img { display: block; max-width: 5rem; max-height: 3.6rem; object-fit: contain; border-radius: 0.2rem; }
  .images .crop { max-width: 7rem; max-height: 2.4rem; }
  .page { position: relative; }
  .gone img { opacity: 0.45; }
  .gone::after { content: ""; position: absolute; left: 0; right: 0; top: 50%; border-top: 2px solid var(--danger); transform: rotate(-25deg); pointer-events: none; }
  .pick { padding: 0.15rem; border: 2px solid var(--border); border-radius: 0.35rem; background: none; }
  .pick.kept { border-color: var(--accent); }
  .text { display: flex; flex-direction: column; gap: 0.1rem; min-width: 0; overflow-wrap: anywhere; }
  .muted { color: var(--muted); }
  .hint { font-size: 0.85rem; }
  details { margin: 0.8rem 0; }
  ul { margin: 0.3rem 0 0; padding-left: 1.2rem; }
</style>
