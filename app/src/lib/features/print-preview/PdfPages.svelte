<script lang="ts">
  // Náhled dokumentu (kniha rodu, životopis, kalendář, formuláře): skutečné stránky PDF pod sebou.
  // Další stránky se dokreslí při posouvání, takže na délce dokumentu skoro nezáleží.
  import { onDestroy, untrack } from "svelte";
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
    const sheet = box?.querySelector("img")?.clientHeight;
    return box && sheet ? Math.min(MAX, Math.ceil((box.scrollTop + box.clientHeight) / sheet) + 1) : STEP;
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

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="pages" bind:this={box} onscroll={scrolled} tabindex="0" role="region" aria-label={tx().label} data-pdf-pages={status}>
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

<style>
  .pages {
    height: 100%; overflow-y: auto; box-sizing: border-box; padding: 0.9rem; display: flex; flex-direction: column; align-items: center; gap: 0.9rem;
    background: var(--bg); border: 1px solid var(--border); border-radius: var(--radius);
  }
  /* papír je bílý i v tmavém vzhledu */
  img { display: block; flex: none; box-sizing: border-box; width: 100%; max-width: 44rem; aspect-ratio: 793.7 / 1122.5; background: #fff; border: 1px solid var(--border); }
  p { margin: auto; color: var(--muted); font-size: 0.9rem; text-align: center; }
  p.top { margin: 0; }
</style>
