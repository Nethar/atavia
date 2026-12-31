<svelte:options namespace="svg" />

<script lang="ts">
  // Obsah boxu osoby ve stromu a v zobrazení: pruh podle pohlaví, portrét
  // a řádky podle šablony boxu. Rámeček a reakce na myš řeší rodič.
  import { mediaUrl } from "./labels";
  import { splitName, years, type NodeBox } from "./treeLayout";
  import { boxGeometry, dupColor } from "./boxStyle";
  import { t } from "$lib/i18n";
  import { tx as marksTx } from "./features/marks/texts";
  import { fullPersonName } from "./personTitle";
  import { focusOf } from "./features/portrait-focus/focus.svelte";
  import { nameMarkBox, NAME_MARK_SHIFT } from "./features/evidence/rows";
  import { imageRect } from "./features/portrait-focus/geometry";

  let {
    node,
    w,
    h,
    photo = "color",
    portraitTop = false,
    portraitShape,
    sample = false,
    tip = true,
    clipId,
  }: {
    node: NodeBox;
    w: number;
    h: number;
    photo?: "color" | "gray" | "none";
    /** Portrét nad řádky (užší a vyšší box). */
    portraitTop?: boolean;
    /** Vybraný tvar portrétu (chybí = podle umístění). */
    portraitShape?: "round" | "square";
    /** Náhled vzhledu: místo chybějícího portrétu šedá silueta. */
    sample?: boolean;
    /** Bublina se jménem (i rodným příjmením) a daty po najetí myší; při tažení vypnutá. */
    tip?: boolean;
    clipId: string;
  } = $props();

  const portrait = $derived(photo !== "none" && node.person.portrait !== null);
  const lines = $derived.by(() => {
    // prázdné řádky se vynechají, zbytek je svisle uprostřed boxu
    if (node.lines) return node.lines.filter((l) => l.text);
    const [given, surname] = splitName(node.person.name, portrait && !portraitTop);
    return [{ text: given }, { text: surname, bold: true }, { text: years(node.person) }];
  });
  /** Kde je portrét a řádky (řádky svisle uprostřed boxu, případně pod portrétem). */
  const geo = $derived(boxGeometry(w, node.headH ?? h, lines.length, portrait, portraitTop, portraitShape));
</script>

<g>
<rect width={w} height={h} rx="8" class="box" class:repeat={node.repeat} class:young={node.young && !node.color} class:ancestor={node.homeAncestor} class:own={!!node.color} class:alt={node.alt && !node.genFill && !node.color && !node.young && !node.homeAncestor} class:gen={!!node.genFill && !node.color && !node.young && !node.homeAncestor} style:--gen={node.genFill} style:fill={node.color} style:stroke={node.border} />
<rect width="4" height={h - 16} x="0" y="8" class="bar" />
{#if geo.image}
  {@const im = geo.image}
  <clipPath id={clipId}>
    {#if im.round}<circle cx={im.x + im.w / 2} cy={im.y + im.h / 2} r={im.w / 2} />{:else}<rect x={im.x} y={im.y} width={im.w} height={im.h} rx="6" />{/if}
  </clipPath>
  {#if sample}
    <g clip-path="url(#{clipId})" class="sample">
      <rect x={im.x} y={im.y} width={im.w} height={im.h} />
      <circle cx={im.x + im.w / 2} cy={im.y + im.h * 0.4} r={im.w * 0.2} class="figure" />
      <ellipse cx={im.x + im.w / 2} cy={im.y + im.h * 1.02} rx={im.w * 0.38} ry={im.h * 0.36} class="figure" />
    </g>
  {:else}
  <!-- výřez míří na obličej; než je nalezený, ukáže se u fotky na výšku její horní část -->
  {@const full = imageRect(im, focusOf(node.person))}
  <image
    href={mediaUrl(node.person.portrait!)}
    x={full.x}
    y={full.y}
    width={full.w}
    height={full.h}
    clip-path="url(#{clipId})"
    preserveAspectRatio="xMidYMin slice"
    class:gray={photo === "gray"}
  />
  {/if}
{/if}
{#if node.nameMark}
  {@const m = nameMarkBox(w)}
  <rect x={m.x} y={m.y} width={m.w} height={m.h} rx={m.rx} class="name-mark" />
{/if}
{#each lines as l, i}
  <text x={geo.textX + (node.nameMark ? NAME_MARK_SHIFT : 0)} y={geo.firstY + i * 16} text-anchor={geo.anchor} class:bold={l.bold} class:small={node.young} class:marked={!!node.nameMark} style:fill={node.ink} style:font-weight={node.bold ? 700 : undefined} style:font-style={node.italic ? "italic" : undefined}>{l.text}</text>
{/each}
{#if node.dup}
  <g class="dup" transform="translate(2 2)" style:--dup={dupColor(node.dup)}>
    <circle r="9" /><text y="3.5" text-anchor="middle">{node.dup}</text>
  </g>
{/if}
{#if !sample && tip}<title>{node.dup ? `${node.repeat ? t().tree.repeatedAncestor(node.dup) : t().tree.firstAncestor(node.dup)}\n` : ""}{fullPersonName(node.person)}{node.nameMark ? ` (${node.nameMark})` : ""}{node.homeAncestor ? `\n${marksTx().ancestorTitle}` : ""}{node.person.birth ? `\n* ${node.person.birth}` : ""}{node.person.death ? `\n† ${node.person.death}` : ""}</title>{/if}
</g>

<style>
  .box { fill: var(--panel); stroke: var(--border-strong); stroke-width: var(--line); filter: drop-shadow(var(--tree-shadow)); }
  :global(.node:hover) .box { stroke: var(--accent); }
  :global(.node.root) .box,
  :global(.node.selected) .box { stroke: var(--accent); stroke-width: 2.5; }
  /* označená je jiná osoba: ta, od které strom je, má jen tenký rámeček a podbarvení */
  :global(.node.origin) .box { stroke-width: 1.25; fill: color-mix(in srgb, var(--accent) 14%, var(--panel)); }
  .bar { fill: var(--unknown); }
  :global(.node.Male) .bar { fill: var(--male); }
  :global(.node.Female) .bar { fill: var(--female); }
  text { fill: var(--muted); font-size: 12px; }
  text.bold { fill: currentColor; font-weight: var(--tree-bold, 600); font-size: 14px; font-family: var(--font-name); }
  :global(.node.colored) text { fill: #4b5058; }
  :global(.node.colored) text.bold { fill: #1d2025; }
  /* neověřený otec nebo matka (Co je doložené): stejná žlutá jako údaj bez zápisu */
  .name-mark { fill: var(--known); }
  text.marked, text.bold.marked { fill: var(--known-ink); }
  .box.repeat { stroke-dasharray: 5 3; }
  /* dítě zemřelé v útlém věku (Vzhled boxů) */
  .box.young { fill: color-mix(in srgb, var(--muted) 10%, var(--panel)); stroke: var(--muted); stroke-width: 2; }
  /* přímý předek domovské osoby (Vzhled boxů): barvy jako na kartě osoby, má přednost před pozadím generace */
  .box.ancestor { stroke: var(--ancestor-mark, #c0392b); stroke-width: 2; }
  .box.ancestor:not(.own) { fill: color-mix(in srgb, var(--ancestor-mark, #c0392b) 10%, var(--panel)); }
  /* každá druhá generace (Vzhled boxů): jemný odstín, ve světlém i tmavém motivu */
  .box.alt { fill: color-mix(in srgb, var(--accent) 7%, var(--panel)); }
  /* vlastní barva generace: ve světlém motivu přesně, v tmavém ztlumená do pozadí, aby text zůstal čitelný */
  .box.gen { fill: var(--gen); }
  :global(html[data-scheme="dark"]) .box.gen { fill: color-mix(in srgb, var(--gen) 30%, var(--panel)); }
  text.small { font-size: 10.5px; }
  text.bold.small { font-size: 12px; }
  .dup circle { fill: var(--dup); stroke: var(--panel); stroke-width: 1.5; }
  .dup text { fill: #fff; font-size: 10px; font-weight: 700; }
  .gray { filter: grayscale(1); }
  .sample rect { fill: color-mix(in srgb, var(--muted) 22%, var(--panel)); }
  .sample .figure { fill: color-mix(in srgb, var(--muted) 45%, var(--panel)); }
</style>
