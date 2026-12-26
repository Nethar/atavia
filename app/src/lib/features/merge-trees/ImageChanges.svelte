<script lang="ts">
  // Snímky, které má soubor GEDCOM odebrat od zápisu z pramene nebo vyměnit. Nic se neprovede,
  // dokud to uživatel nezaškrtne; zároveň vidí, jestli se obrázek smaže, nebo zůstane jinde.
  import { hoverPreview } from "../media/hoverPreview";
  import { imageUrl, sizeLabel } from "../media/api";
  import { savedBytes, staysAt, type ImageChange, type ImagePlan, type ImageUse } from "./images";
  import { ix } from "./imageTexts";

  let {
    plan,
    choices = $bindable(),
    previews,
  }: {
    plan: ImagePlan;
    choices: Record<string, unknown>;
    /** Náhledy nových obrázků podle čísla média ze souboru. */
    previews: Record<number, string>;
  } = $props();

  const picked = $derived(plan.changes.filter((c) => choices[c.key] === true).length);
  const saved = $derived(savedBytes(plan.changes, choices));

  function pickAll(on: boolean) {
    choices = { ...choices, ...Object.fromEntries(plan.changes.map((c) => [c.key, on])) };
  }
  const place = (u: ImageUse) => [u.name, u.what].filter(Boolean).join(", ");
  const source = (u: ImageUse) => [u.book, u.page].filter(Boolean).join(", ");
  /** Zápis u víc událostí má knihu a stranu společnou, vypíše se jednou. */
  const sources = (c: ImageChange) => [...new Set(c.uses.map(source).filter(Boolean))];
  const label = (c: ImageChange) => `${c.action === "remove" ? ix().remove : ix().replace}: ${c.title || ix().image}`;
</script>

<section class="images" aria-label={ix().heading}>
  {#if plan.changes.length}
    <h3>{ix().heading}</h3>
    <div class="all">
      <label>
        <input
          type="checkbox"
          checked={picked === plan.changes.length}
          indeterminate={picked > 0 && picked < plan.changes.length}
          onchange={(e) => pickAll(e.currentTarget.checked)}
        />
        {ix().all(plan.changes.length)}
      </label>
      <span class="muted" role="status">{ix().picked(picked)}{#if saved}&ensp;{ix().willFree(sizeLabel(saved))}{/if}</span>
    </div>
    {#each plan.changes as c (c.key)}
      {@const stays = c.action === "remove" ? staysAt(c, plan.changes, choices) : []}
      <label class="change" class:on={choices[c.key] === true}>
        <input type="checkbox" checked={choices[c.key] === true} onchange={(e) => (choices[c.key] = e.currentTarget.checked)} aria-label={label(c)} />
        <span class="thumbs">
          <img src={imageUrl(c.media)} alt={c.title} use:hoverPreview={imageUrl(c.media)} />
          {#if c.new_media !== null}
            <span class="arrow" aria-hidden="true">→</span>
            {#if previews[c.new_media]}<img src={previews[c.new_media]} alt={ix().newImage} use:hoverPreview={previews[c.new_media]} />{/if}
          {/if}
        </span>
        <span class="text">
          <b>{label(c)}</b>
          {#each c.uses as u}<span>{place(u)}</span>{/each}
          {#each sources(c) as s}<span class="muted">{s}</span>{/each}
        </span>
        <span class="result">
          {#if c.action === "replace"}
            <span>{c.linked ? ix().linkChanges : `${sizeLabel(c.size)} → ${sizeLabel(c.new_size)}`}</span>
            {#if new Set(c.uses.map((u) => u.record)).size > 1}<span>{ix().everywhere}</span>{/if}
            {#if c.frames_lost}<span class="warn">{ix().framesLost(c.frames_lost)}</span>{/if}
          {:else if stays.length}
            <span>{ix().stays}</span>
            {#each stays as u}<span class="muted">{[place(u), u.page].filter(Boolean).join(", ")}</span>{/each}
          {:else if c.linked}
            <span>{ix().linkGoes}</span>
          {:else}
            <span>{ix().deleted(sizeLabel(c.size))}</span>
          {/if}
        </span>
      </label>
    {/each}
  {/if}
  {#if plan.skipped.length}
    <details open={plan.skipped.length <= 5}>
      <summary>{ix().skipped(plan.skipped.length)}</summary>
      <ul>{#each plan.skipped as s}<li>{s}</li>{/each}</ul>
    </details>
  {/if}
</section>

<style>
  .images { margin-bottom: 1rem; font-size: 0.9rem; }
  h3 { font-size: 0.9rem; margin: 0 0 0.3rem; }
  .all { display: flex; flex-wrap: wrap; gap: 0.3rem 1rem; padding: 0.2rem 0.5rem 0.45rem; }
  .all label { display: flex; gap: 0.5rem; align-items: center; }
  .change {
    display: grid; grid-template-columns: auto 9.5rem 1fr 14rem; gap: 0.6rem; align-items: start; padding: 0.45rem 0.5rem;
    margin-bottom: 0.35rem; border: 1px solid var(--border); border-radius: 0.35rem; cursor: pointer;
  }
  .change.on { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 8%, transparent); }
  .thumbs { display: flex; gap: 0.3rem; align-items: center; }
  .thumbs img { max-width: 4rem; max-height: 4rem; min-width: 1.5rem; object-fit: contain; border-radius: 0.2rem; background: var(--panel-2); }
  .thumbs img:only-child { max-width: 9rem; }
  .text, .result { display: flex; flex-direction: column; gap: 0.1rem; min-width: 0; overflow-wrap: anywhere; }
  .muted { color: var(--muted); }
  .warn { color: var(--danger); }
  details { margin-top: 0.6rem; }
  ul { margin: 0.3rem 0 0; padding-left: 1.2rem; }
</style>
