<script lang="ts">
  // Označování obličejů na fotce: tahem myši se zakreslí rámeček, pak se vybere osoba.
  // Označená osoba se k fotce zároveň přiřadí; zrušení označení ji od fotky neodebírá.
  import { t } from "$lib/i18n";
  import Modal from "$lib/Modal.svelte";
  import PersonPicker from "$lib/PersonPicker.svelte";
  import type { Edited, PersonRef, PersonSummary } from "$lib/types";
  import { imageUrl } from "../media/api";
  import { faces, MIN_SIZE, overlap, rectFrom, type DetectedFace, type FaceRect, type FaceTag } from "./api";
  import { tx } from "./texts";

  let {
    media,
    caption,
    version = 0,
    linked = [],
    people,
    onchanged,
    onerror,
    onclose,
  }: {
    media: number;
    /** Název fotky do nadpisu. */
    caption: string;
    version?: number;
    /** Osoby přiřazené k fotce (nabídnou se ve výběru první). */
    linked?: PersonRef[];
    people: PersonSummary[];
    onchanged: (edited: Edited<unknown>) => void;
    onerror: (message: string) => void;
    onclose: () => void;
  } = $props();

  let tags = $state<FaceTag[]>([]);
  let ratio = $state(1);
  let frame = $state<HTMLDivElement | null>(null);
  let start = $state<{ x: number; y: number } | null>(null);
  let draft = $state<FaceRect | null>(null);
  let picking = $state(false);
  let selected = $state<number | null>(null);
  let hover = $state<number | null>(null);
  /** Návrhy programu; `null` = ještě se hledá, `undefined` = hledání selhalo. */
  let detected = $state<DetectedFace[] | null | undefined>(null);

  async function load() {
    try {
      tags = await faces.list(media);
    } catch (e) {
      onerror(String(e));
    }
  }
  $effect(() => {
    void media;
    load();
  });

  $effect(() => {
    const url = imageUrl(media, version);
    detected = null;
    faces.detect(url).then(
      (found) => (detected = found),
      () => (detected = undefined),
    );
  });

  // návrhy, které ještě nikdo neoznačil
  const suggestions = $derived(
    (detected ?? []).filter((d) => !tags.some((f) => overlap(f.rect, d.rect) > 0.3)),
  );

  function accept(rect: FaceRect) {
    draft = { ...rect };
    selected = untagged.length === 1 ? untagged[0].id : null;
    picking = true;
  }

  const untagged = $derived(linked.filter((p) => !tags.some((f) => f.person.id === p.id)));
  // přiřazené osoby bez označení nahoře, ostatní za nimi
  const ordered = $derived([
    ...people.filter((p) => untagged.some((u) => u.id === p.id)),
    ...people.filter((p) => !untagged.some((u) => u.id === p.id)),
  ]);

  function point(e: PointerEvent): { x: number; y: number } {
    const r = frame!.getBoundingClientRect();
    return { x: (e.clientX - r.left) / r.width, y: (e.clientY - r.top) / r.height };
  }

  function down(e: PointerEvent) {
    if (e.button !== 0 || !frame) return;
    e.preventDefault();
    frame.setPointerCapture?.(e.pointerId);
    start = point(e);
    draft = null;
    picking = false;
  }
  function move(e: PointerEvent) {
    if (!start) return;
    const p = point(e);
    draft = rectFrom(start.x, start.y, p.x, p.y);
  }
  function up(e: PointerEvent) {
    if (!start) return;
    const p = point(e);
    draft = rectFrom(start.x, start.y, p.x, p.y);
    start = null;
    if (draft.w < MIN_SIZE || draft.h < MIN_SIZE) {
      draft = null;
      return;
    }
    selected = untagged.length === 1 ? untagged[0].id : null;
    picking = true;
  }

  function discard() {
    draft = null;
    picking = false;
    selected = null;
  }

  async function apply(person: number, rect: FaceRect | null) {
    try {
      onchanged((await faces.set(media, person, rect)) as Edited<unknown>);
      await load();
    } catch (e) {
      onerror(String(e));
    }
  }

  async function save(person = selected) {
    if (person === null || !draft) return;
    const rect = $state.snapshot(draft);
    discard();
    await apply(person, rect);
  }

  const pct = (v: number) => `${(v * 100).toFixed(3)}%`;
</script>

<Modal title={tx().title(caption)} onclose={onclose} wide>
  <div class="layout">
  <div class="stage">
    <div
      class="frame"
      bind:this={frame}
      style:aspect-ratio={ratio}
      style:max-width={`calc(62vh * ${ratio})`}
      role="application"
      aria-label={tx().hint}
      onpointerdown={down}
      onpointermove={move}
      onpointerup={up}
      onpointercancel={() => (start = null)}
    >
      <img
        src={imageUrl(media, version)}
        alt={caption}
        draggable="false"
        onload={(e) => {
          const img = e.currentTarget as HTMLImageElement;
          if (img.naturalWidth && img.naturalHeight) ratio = img.naturalWidth / img.naturalHeight;
        }}
      />
      {#each tags as f (f.person.id)}
        <div
          class="box"
          class:hot={hover === f.person.id}
          style:left={pct(f.rect.x)}
          style:top={pct(f.rect.y)}
          style:width={pct(f.rect.w)}
          style:height={pct(f.rect.h)}
          aria-label={tx().faceOf(f.person.name)}
        >
          <span class="name">{f.person.name}</span>
        </div>
      {/each}
      {#if !picking}
        {#each suggestions as d, i (i)}
          <button
            class="box suggestion"
            style:left={pct(d.rect.x)}
            style:top={pct(d.rect.y)}
            style:width={pct(d.rect.w)}
            style:height={pct(d.rect.h)}
            title={tx().suggestionTitle}
            aria-label={tx().suggestionTitle}
            onpointerdown={(e) => e.stopPropagation()}
            onclick={() => accept(d.rect)}
          ><span class="name">?</span></button>
        {/each}
      {/if}
      {#if draft}
        <div
          class="box draft"
          style:left={pct(draft.x)}
          style:top={pct(draft.y)}
          style:width={pct(draft.w)}
          style:height={pct(draft.h)}
        ></div>
      {/if}
    </div>
  </div>

  <div class="side">
  <p class="muted small hint">{tx().hint}</p>
  <p class="muted small status">
    {#if detected === null}
      {tx().detecting}
    {:else if detected === undefined}
      {tx().detectFailed}
    {:else if suggestions.length}
      {tx().suggested(suggestions.length)}
    {:else}
      {tx().noneSuggested}
    {/if}
  </p>
  {#if picking}
    <div class="pick">
      <div class="label">{tx().who}</div>
      <PersonPicker people={ordered} bind:selected onpick={(id) => save(id)} />
      <div class="row">
        <button onclick={discard}>{tx().cancel}</button>
        <button class="primary" onclick={() => save()} disabled={selected === null}>{tx().save}</button>
      </div>
    </div>
  {:else}
    <div class="label">{tx().tagged}</div>
    {#if tags.length}
      <ul class="tags">
        {#each tags as f (f.person.id)}
          <li onpointerenter={() => (hover = f.person.id)} onpointerleave={() => (hover = null)}>
            <span>{f.person.name}</span>
            <button class="x" title={tx().remove} aria-label={tx().remove} onclick={() => apply(f.person.id, null)}>×</button>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="muted small">{tx().none}</p>
    {/if}
    {#if untagged.length}
      <p class="muted small">{tx().untagged} {untagged.map((p) => p.name).join(", ")}</p>
    {/if}
  {/if}
  </div>
  </div>

  {#snippet footer()}
    <span style="flex: 1"></span>
    <button class="primary" onclick={onclose}>{t().common.close}</button>
  {/snippet}
</Modal>

<style>
  .layout { display: grid; grid-template-columns: minmax(0, 1.5fr) minmax(14rem, 1fr); gap: 1.25rem; align-items: start; }
  .side { display: flex; flex-direction: column; min-width: 0; }
  .hint { margin: 0; }
  /* flex-start: roztažená položka by ve WebKitu nezměnila výšku po načtení fotky (fotka by byla čtvercová) */
  .stage { display: flex; justify-content: center; align-items: flex-start; }
  .frame {
    position: relative; width: 100%; cursor: crosshair; user-select: none; -webkit-user-select: none; touch-action: none;
    background: #0001; border-radius: 0.3rem; overflow: hidden;
  }
  .frame img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: fill; pointer-events: none; }
  .box {
    position: absolute; border: 2px solid #fff; box-shadow: 0 0 0 1px #0009, inset 0 0 0 1px #0006;
    border-radius: 0.2rem; pointer-events: none;
  }
  .box.hot { border-color: var(--accent); }
  .box.suggestion {
    pointer-events: auto; cursor: pointer; padding: 0; background: transparent; border-style: dashed;
    border-color: #ffd54a;
  }
  .box.suggestion:hover, .box.suggestion:focus-visible { background: #ffd54a33; }
  .box.suggestion .name { background: #ffd54a; color: #000; }
  .status { margin: 0.4rem 0 0; }
  .box.draft { border-style: dashed; border-color: var(--accent); }
  .name {
    position: absolute; left: 50%; top: 100%; transform: translate(-50%, 0.2rem); white-space: nowrap;
    background: #000b; color: #fff; font-size: 0.75rem; padding: 0.05rem 0.35rem; border-radius: 0.2rem;
  }
  .label { font-size: 0.85rem; color: var(--muted); margin: 0.6rem 0 0.3rem; }
  .pick { display: flex; flex-direction: column; gap: 0.4rem; }
  .row { display: flex; gap: 0.4rem; justify-content: flex-end; }
  .tags { list-style: none; margin: 0; padding: 0; display: flex; flex-wrap: wrap; gap: 0.4rem; }
  .tags li {
    display: flex; align-items: center; gap: 0.3rem; border: 1px solid var(--border); border-radius: 1rem;
    padding: 0.1rem 0.2rem 0.1rem 0.6rem; font-size: 0.85rem;
  }
  .x { border: none; background: transparent; padding: 0 0.3rem; cursor: pointer; color: var(--muted); }
  .muted { color: var(--muted); }
  .small { font-size: 0.85rem; }
  .pick :global(ul) { height: 14rem; }
  @media (max-width: 40rem) { .layout { grid-template-columns: 1fr; } }
</style>
