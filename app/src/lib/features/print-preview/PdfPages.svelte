<script lang="ts">
  // Náhled dokumentu (kniha rodu, životopis, kalendář, formuláře): skutečné stránky PDF pod sebou.
  // Další stránky se dokreslí při posouvání, takže na délce dokumentu skoro nezáleží.
  import { onDestroy, tick, untrack } from "svelte";
  import { splitPages } from "./pages";
  import { tx } from "./texts";

  let {
    load,
    key,
    note = "",
  }: {
    /** Stránky `from` až `from + count` jako odpověď `page_preview::response`. */
    load: (from: number, count: number, scale: number) => Promise<ArrayBuffer>;
    /** Na čem stránky závisí (volby, verze rodokmenu): po změně se náhled překreslí. */
    key: string;
    /** Poznámka nad stránkami, dokud nejsou vidět všechny. */
    note?: string;
  } = $props();

  /** Kolik stránek se nakreslí najednou a kolik nejvýš: náhled není prohlížeč celého dokumentu. */
  const STEP = 3;
  const MAX = 30;
  const PAGE_WIDTH = 794;

  /** Stránka přes celou šířku náhledu, nebo celá najednou. Volba platí pro všechny náhledy stránek. */
  type View = "width" | "page";
  const VIEW_KEY = "pdfPagesView";
  let view = $state<View>(localStorage.getItem(VIEW_KEY) === "page" ? "page" : "width");
  let height = $state(0);

  let pages = $state.raw<string[]>([]);
  let more = $state(false);
  let status = $state<"loading" | "ready" | "failed">("loading");
  let box: HTMLDivElement | undefined = $state();
  let current = 0;
  /** Jádro kreslí vždy jen jednu dávku, zastaralé čekající dávky se přeskočí. */
  let queue: Promise<void> = Promise.resolve();

  function release(urls: string[]) {
    for (const url of urls) URL.revokeObjectURL(url);
  }

  async function draw(mine: number, from: number, count: number) {
    if (mine !== current) return;
    status = "loading";
    try {
      const width = box?.clientWidth || 600;
      const scale = Math.min(2, Math.max(0.5, (width * devicePixelRatio) / PAGE_WIDTH));
      const data = await load(from, count, scale);
      if (mine !== current) return;
      const part = splitPages(data);
      const urls = part.pages.map((png) => URL.createObjectURL(new Blob([png], { type: "image/png" })));
      if (from === 0) release(pages);
      pages = from === 0 ? urls : [...pages, ...urls];
      more = part.more;
      status = "ready";
    } catch (e) {
      console.error("Náhled stránek", e);
      if (mine === current) status = "failed";
    }
  }

  const add = (mine: number, from: number, count: number) => (queue = queue.then(() => draw(mine, from, count)));

  /** Kolik stránek je potřeba, aby po překreslení zůstalo vidět totéž místo. */
  function seen() {
    if (!box) return STEP;
    const edge = box.getBoundingClientRect().bottom;
    return Math.min(MAX, [...box.querySelectorAll("img")].filter((i) => i.getBoundingClientRect().top < edge).length + 1);
  }

  /** Přepne velikost stránek; stránka, která je nahoře, zůstane vidět. */
  async function show(next: View) {
    const edge = box?.getBoundingClientRect().top ?? 0;
    const first = [...(box?.querySelectorAll("img") ?? [])].find((i) => i.getBoundingClientRect().bottom > edge + 40);
    view = next;
    localStorage.setItem(VIEW_KEY, next);
    await tick();
    if (box && first) box.scrollTop += first.getBoundingClientRect().top - box.getBoundingClientRect().top - 14;
    // menších stránek se vejde víc
    scrolled();
  }

  $effect(() => {
    void key;
    const mine = ++current;
    // první náhled hned, při psaní názvu a klikání do voleb až po chvilce klidu
    const timer = setTimeout(() => add(mine, 0, Math.max(STEP, seen())), untrack(() => pages.length) ? 350 : 30);
    return () => clearTimeout(timer);
  });

  function scrolled() {
    if (!box || status !== "ready" || !more || pages.length >= MAX) return;
    if (box.scrollHeight - box.scrollTop - box.clientHeight < box.clientHeight) {
      status = "loading";
      add(current, pages.length, Math.min(STEP, MAX - pages.length));
    }
  }

  onDestroy(() => {
    current++;
    release(pages);
  });
</script>

<div class="preview">
<div class="seg" role="radiogroup" aria-label={tx().pageSize}>
  {#each [["width", tx().enlarged], ["page", tx().fitPage]] as const as [value, label] (value)}
    <label class:on={view === value}><input type="radio" name="pdf-pages-view" {value} checked={view === value} onchange={() => show(value)} /> {label}</label>
  {/each}
</div>
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="pages" class:whole={view === "page"} style:--box="{height}px" bind:this={box} bind:clientHeight={height} onscroll={scrolled} tabindex="0" role="region" aria-label={tx().label} data-pdf-pages={status}>
  {#if note && more}<p class="top">{note}</p>{/if}
  {#each pages as url, i (url)}
    <img src={url} alt={String(i + 1)} onload={scrolled} />
  {/each}
  {#if status === "failed"}
    <p>{tx().failed}</p>
  {:else if status === "loading" && !pages.length}
    <p>{tx().loading}</p>
  {:else if more && pages.length >= MAX}
    <p>{tx().firstPages(pages.length)}</p>
  {/if}
</div>
</div>

<style>
  .preview { height: 100%; display: flex; flex-direction: column; gap: 0.5rem; }
  .seg { display: inline-flex; flex: none; align-self: flex-end; border: 1px solid var(--border); border-radius: 0.5rem; overflow: hidden; font-size: 0.9rem; }
  .seg label { display: flex; align-items: center; gap: 0.3rem; padding: 0.2rem 0.7rem; cursor: pointer; }
  .seg label + label { border-left: 1px solid var(--border); }
  .seg label.on { background: var(--accent-soft, rgb(0 0 0 / 0.08)); font-weight: 600; }
  .seg input { margin: 0; }
  .pages {
    flex: 1; min-height: 0; overflow-y: auto; box-sizing: border-box; padding: 0.9rem; display: flex; flex-direction: column; align-items: center; gap: 0.9rem;
    background: var(--bg); border: 1px solid var(--border); border-radius: var(--radius);
  }
  /* papír je bílý i v tmavém vzhledu */
  img { display: block; flex: none; box-sizing: border-box; width: 100%; max-width: 44rem; aspect-ratio: 793.7 / 1122.5; background: #fff; border: 1px solid var(--border); }
  /* celá stránka na výšku náhledu, do širokého okna se jich vejde víc vedle sebe */
  .whole { flex-flow: row wrap; justify-content: center; align-content: flex-start; align-items: flex-start; }
  .whole img { width: min(100%, (var(--box) - 1.8rem) * 0.7071); max-width: none; }
  .whole p { flex: 1 0 100%; }
  p { margin: auto; color: var(--muted); font-size: 0.9rem; text-align: center; }
  p.top { margin: 0; }
</style>
