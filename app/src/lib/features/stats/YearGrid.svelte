<script lang="ts">
  import { t } from "$lib/i18n";
  // Kalendář roku: mřížka 12 měsíců × 31 dní s počty, součty a jmény u políček.
  import { months } from "../anniversaries/calendar";
  import { CALENDARS, DAYS, daysInMonth, entryText, type CalendarDay, type CalendarKind, type Highlights } from "./highlights";
  import { tx } from "./texts";

  let { data, go }: { data: Highlights; go: (id: number) => void } = $props();

  /** Kolik záznamů ukáže bublina; všechny jsou po klepnutí pod mřížkou. */
  const IN_TIP = 12;

  const saved = localStorage.getItem("statsCalendar") as CalendarKind | null;
  let kind = $state<CalendarKind>(saved && CALENDARS.includes(saved) ? saved : "births");
  $effect(() => localStorage.setItem("statsCalendar", kind));

  const calendar = $derived(data[kind]);
  const byDay = $derived(new Map(calendar.days.map((d) => [`${d.month}-${d.day}`, d])));
  const maxMonth = $derived(Math.max(1, ...calendar.months));
  const maxDay = $derived(Math.max(1, ...calendar.month_days));

  let selected = $state<string | null>(null);
  const open = $derived(selected ? byDay.get(selected) : undefined);

  let tip = $state<{ day: CalendarDay; x: number; y: number; left: boolean } | null>(null);
  function show(e: Event, day: CalendarDay) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const left = r.left > window.innerWidth / 2;
    tip = { day, x: left ? window.innerWidth - r.right : r.left, y: r.bottom + 4, left };
  }
  const dayText = (d: CalendarDay) => t().dates.dayMonth(d.day, d.month);
</script>

<div class="kinds" role="radiogroup" aria-label={tx().tabYear}>
  {#each CALENDARS as k (k)}
    <button role="radio" aria-checked={kind === k} class:active={kind === k} onclick={() => ((kind = k), (selected = null), (tip = null))}>{tx()[k]}</button>
  {/each}
</div>
<p class="muted small">{tx().yearNote}</p>
<table>
  <thead>
    <tr><th></th>{#each DAYS as d (d)}<th scope="col">{d}</th>{/each}<th scope="col">Σ</th></tr>
  </thead>
  <tbody>
    {#each months() as name, i (i)}
      <tr>
        <th scope="row">{name}</th>
        {#each DAYS as d (d)}
          {@const cell = byDay.get(`${i + 1}-${d}`)}
          {#if d > daysInMonth(i + 1)}
            <td class="no">×</td>
          {:else if cell}
            <td>
              <button
                class="day l{cell.level}"
                class:selected={open === cell}
                aria-label="{dayText(cell)}: {cell.count}"
                onmouseenter={(e) => show(e, cell)}
                onfocus={(e) => show(e, cell)}
                onmouseleave={() => (tip = null)}
                onblur={() => (tip = null)}
                onclick={() => ((selected = `${cell.month}-${cell.day}`), (tip = null))}>{cell.count}</button
              >
            </td>
          {:else}
            <td></td>
          {/if}
        {/each}
        <td class="sum" class:max={calendar.months[i] === maxMonth}>{calendar.months[i]}</td>
      </tr>
    {/each}
  </tbody>
  <tfoot>
    <tr>
      <th scope="row">Σ</th>
      {#each calendar.month_days as n, i (i)}<td class="sum" class:max={n === maxDay}>{n}</td>{/each}
      <td class="sum">{calendar.total}</td>
    </tr>
  </tfoot>
</table>
<p class="filled">{tx().daysFilled(calendar.days.length)}</p>
{#if open}
  <section class="names">
    <h3>{dayText(open)}</h3>
    <ul>
      {#each open.entries as e, i (i)}
        <li>
          {#each e.persons as p, j (p.id)}{#if j > 0}{", "}{/if}<button class="person" onclick={() => go(p.id)}>{p.name}</button>{/each}
          <span class="muted">({e.year})</span>
        </li>
      {/each}
      {#if open.count > open.entries.length}<li class="muted">{tx().more(open.count - open.entries.length)}</li>{/if}
    </ul>
  </section>
{/if}
{#if tip}
  <div class="tip" role="tooltip" style:top="{tip.y}px" style:left={tip.left ? "auto" : `${tip.x}px`} style:right={tip.left ? `${tip.x}px` : "auto"}>
    <strong>{dayText(tip.day)}</strong>
    {#each tip.day.entries.slice(0, IN_TIP) as e, i (i)}<div>{entryText(e)}</div>{/each}
    {#if tip.day.count > IN_TIP}<div class="muted">{tx().more(tip.day.count - IN_TIP)}</div>{/if}
  </div>
{/if}

<style>
  .kinds { display: inline-flex; border: 1px solid var(--border); border-radius: var(--radius); overflow: hidden; }
  .kinds button { border: none; border-radius: 0; background: transparent; }
  .kinds button.active { background: var(--accent); color: var(--accent-ink); }
  .muted { color: var(--muted); }
  .small { font-size: 0.85rem; margin: 0.5rem 0; }
  table { width: 100%; table-layout: fixed; border-collapse: separate; border-spacing: 1px; font-size: 0.72rem; font-variant-numeric: tabular-nums; }
  th, td { padding: 0; height: 1.5rem; text-align: center; border-radius: 3px; }
  th { font-weight: 500; color: var(--muted); }
  tr > th:first-child { width: 4.3rem; text-align: left; }
  tr > :last-child { width: 2rem; }
  tbody td { background: color-mix(in srgb, var(--border) 35%, transparent); }
  tbody td.no { background: none; color: var(--muted); opacity: 0.6; }
  tbody td.sum, .sum { background: none; color: var(--muted); }
  .sum.max { color: var(--accent); font-weight: 700; }
  .day { display: block; width: 100%; height: 100%; padding: 0; border: none; border-radius: 3px; font: inherit; color: var(--text); cursor: pointer; }
  .day:hover, .day.selected { outline: 2px solid var(--accent); }
  .l1 { background: color-mix(in srgb, var(--accent) 18%, var(--panel)); }
  .l2 { background: color-mix(in srgb, var(--accent) 34%, var(--panel)); }
  .l3 { background: color-mix(in srgb, var(--accent) 52%, var(--panel)); }
  .l4 { background: var(--accent); color: var(--accent-ink); }
  .filled { text-align: center; margin: 0.6rem 0; }
  h3 { margin: 0 0 0.3rem; font-size: 0.95rem; }
  .names ul { margin: 0; padding-left: 1.2rem; columns: 18rem; }
  .person { border: none; background: transparent; padding: 0; color: var(--accent); text-align: left; }
  .person:hover { text-decoration: underline; }
  .tip {
    position: fixed; z-index: 30; max-width: 22rem; padding: 0.4rem 0.7rem; font-size: 0.82rem; pointer-events: none;
    background: var(--panel); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--shadow-lg);
  }
</style>
