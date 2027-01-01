<script lang="ts">
  // Mřížka velkých náhledů ve skupinách podle let, pod každým název a osoby.
  import { SvelteSet } from "svelte/reactivity";
  import { caption, kindLabel, personsLabel } from "./api";
  import type { Entry, YearGroup } from "./gallery";
  import { gx } from "./galleryTexts";
  import Marked from "./Marked.svelte";
  import MediaThumb from "./MediaThumb.svelte";
  import MediaWho from "./MediaWho.svelte";
  import { tx } from "./texts";

  let {
    groups,
    words,
    last,
    scroller,
    onopen,
  }: {
    groups: YearGroup<Entry>[];
    words: string[];
    /** Naposledy otevřený soubor, po návratu do galerie je orámovaný. */
    last: number | null;
    /** Posouvaný prvek, ve kterém galerie je. */
    scroller: HTMLElement | null;
    onopen: (id: number) => void;
  } = $props();

  /** Jen náhledy poblíž viditelné části: skeny mívají několik MB a v paměti by se hromadily. */
  const near = new SvelteSet<number>();
  const ids = new WeakMap<Element, number>();
  let observer = $state.raw<IntersectionObserver | null>(null);
  $effect(() => {
    if (!scroller) return;
    const o = new IntersectionObserver(
      (seen) => {
        for (const s of seen) {
          const id = ids.get(s.target);
          if (id === undefined) continue;
          if (s.isIntersecting) near.add(id);
          else near.delete(id);
        }
      },
      { root: scroller, rootMargin: "800px 0px" },
    );
    observer = o;
    return () => o.disconnect();
  });
  function watch(node: HTMLElement, { id, o }: { id: number; o: IntersectionObserver | null }) {
    ids.set(node, id);
    o?.observe(node);
    return {
      update: (next: { id: number; o: IntersectionObserver | null }) => {
        if (next.o === o) return;
        o = next.o;
        o?.observe(node);
      },
      destroy: () => {
        o?.unobserve(node);
        near.delete(id);
      },
    };
  }

  const title = (g: YearGroup<Entry>) =>
    g.from !== null ? (g.to !== null ? `${g.from}–${g.to - 1}` : gx().since(g.from)) : g.to !== null ? gx().before(g.to) : gx().noYear;
  /** Název s rokem; rok, který už v názvu je, se neopakuje. */
  const label = ({ m }: Entry) => (m.title && m.year && m.title.includes(m.year) ? m.title : caption(m));
  const tag = ({ m, persons }: Entry) =>
    m.kind === "document" ? kindLabel(m.kind) : persons.length > 2 ? personsLabel(persons.length) : "";
</script>

{#each groups as g (`${g.from}-${g.to}`)}
  <section>
    <h3>{title(g)} <span>{gx().count(g.items.length)}</span></h3>
    <div class="grid">
      {#each g.items as e (e.m.id)}
        <button class="photo" class:on={last === e.m.id} onclick={() => onopen(e.m.id)} data-media={e.m.id}>
          <span class="thumb" use:watch={{ id: e.m.id, o: observer }}>
            {#if near.has(e.m.id)}<MediaThumb item={e.m} />{/if}
            {#if tag(e)}<span class="tag">{tag(e)}</span>{/if}
            {#if !e.m.embedded && !e.m.missing}<span class="tag link">{tx().linkTag}</span>{/if}
          </span>
          <span class="name" title={e.m.comment || undefined}><Marked text={label(e)} {words} /></span>
          <span class="who"><MediaWho entry={e} {words} /></span>
        </button>
      {/each}
    </div>
  </section>
{/each}

<style>
  section + section { margin-top: 1rem; }
  h3 { position: sticky; top: 0; z-index: 1; margin: 0; padding: 0.3rem 0.2rem 0.45rem; background: var(--panel); font-size: 0.95rem; font-weight: 600; }
  h3 span { margin-left: 0.3rem; color: var(--muted); font-weight: 400; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(11.5rem, 1fr)); gap: 0.9rem 0.75rem; padding: 0 0.3rem 0.3rem; }
  .photo { display: block; scroll-margin-top: 2.5rem; min-width: 0; padding: 0; border: none; border-radius: var(--radius); background: none; box-shadow: none; text-align: left; }
  .thumb { position: relative; display: block; aspect-ratio: 7 / 5; overflow: hidden; border: 1px solid var(--border); border-radius: var(--radius); background: var(--panel-2); }
  /* hlavy bývají na snímku nahoře, u vysokých fotek by je výřez uprostřed uřízl */
  .thumb :global(img) { object-position: 50% 20%; }
  .photo:hover .thumb { border-color: var(--accent); }
  .photo.on .thumb { outline: 3px solid var(--accent); outline-offset: 1px; }
  .tag { position: absolute; top: 0.4rem; right: 0.4rem; padding: 0.1rem 0.45rem; border-radius: 0.35rem; background: rgb(20 28 45 / 0.72); color: #fff; font-size: 0.75rem; }
  .tag.link { right: auto; left: 0.4rem; }
  .name, .who { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .name { margin-top: 0.35rem; font-weight: 600; font-size: 0.9rem; }
  .who { color: var(--muted); font-size: 0.82rem; }
</style>
