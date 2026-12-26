<script lang="ts">
  import { t } from "$lib/i18n";
  import { tx } from "./texts";
  // Výročí narození, úmrtí a svatby pro zvolený den či měsíc, nejbližší výročí,
  // kalendář výročí do PDF a .ics a připomenutí po otevření rodokmenu.
  import { invoke } from "@tauri-apps/api/core";
  import { save } from "@tauri-apps/plugin-dialog";
  import Modal from "$lib/Modal.svelte";
  import Panel from "$lib/Panel.svelte";
  import type { FeatureProps } from "../types";
  import {
    dayMonth,
    errorText,
    FILTER_KEYS,
    fromIso,
    loadSettings,
    months,
    printPdf,
    savePdf,
    saveSettings,
    toIso,
    today,
    weddingNames,
    weekday,
    whenText,
    type Anniversary,
    type AnniversaryFilter,
    type Block,
    type PdfDocument,
    type Ymd,
  } from "./calendar";
  import { reminder } from "./state";

  let { app, onclose }: FeatureProps = $props();

  let settings = $state(loadSettings());
  $effect(() => saveSettings($state.snapshot(settings)));

  // Připomenutí po otevření rodokmenu, nebo celé okno výročí.
  let remindList = $state<Anniversary[] | null>(reminder.list);
  reminder.list = null;
  let tab = $state<"list" | "calendar" | "weddings">("list");

  let date = $state(toIso(today()));
  let scope = $state<"day" | "month" | "upcoming">("month");
  let upcomingDays = $state(30);
  let list = $state<Anniversary[] | null>(null);
  let error = $state("");

  $effect(() => {
    if (remindList) return;
    const d = fromIso(date);
    const filter = $state.snapshot(settings.filter);
    const s = scope;
    const days = upcomingDays;
    void app.version;
    if (!d) return;
    list = null;
    const req =
      s === "upcoming"
        ? invoke<Anniversary[]>("calendar_upcoming", { today: d, days, filter })
        : invoke<Anniversary[]>("calendar_anniversaries", { date: d, scope: s, filter });
    req.then((l) => (list = l)).catch((e) => (error = errorText(e)));
  });

  function shift(step: number) {
    const d = fromIso(date);
    if (!d) return;
    const js = new Date(d.year, d.month - 1, d.day);
    js.setFullYear(d.year);
    if (scope === "month") js.setMonth(js.getMonth() + step, 1);
    else js.setDate(js.getDate() + step);
    date = toIso({ year: js.getFullYear(), month: js.getMonth() + 1, day: js.getDate() });
  }

  // přehled zůstává v levém sloupci, vpravo se jen ukáže karta
  function go(id: number) {
    app.go(id);
  }

  const selectedDate = $derived(fromIso(date));
  const heading = $derived.by(() => {
    const d = selectedDate;
    if (!d) return "";
    if (scope === "month") return `${months()[d.month - 1]} ${d.year}`;
    if (scope === "upcoming") return tx().upcomingHeading(t().dates.numeric(d.day, d.month, d.year), upcomingDays);
    return `${weekday(d)} ${t().dates.numeric(d.day, d.month, d.year)}`;
  });

  // ── Kalendář ──
  const now = today();
  let year = $state(now.month === 12 ? now.year + 1 : now.year);
  let pagePerMonth = $state(true);
  let remindIcs = $state(false);
  let working = $state(false);

  async function calendarDoc(): Promise<PdfDocument> {
    // prázdné nebo desetinné pole roku
    const y = Math.min(9999, Math.max(1, Math.trunc(Number(year) || now.year)));
    const all = await invoke<Anniversary[]>("calendar_anniversaries", {
      date: { year: y, month: 1, day: 1 },
      scope: "year",
      filter: $state.snapshot(settings.calendarFilter),
    });
    const blocks: Block[] = [];
    for (let m = 1; m <= 12; m++) {
      const items = all.filter((a) => a.month === m && a.on);
      if (m > 1 && pagePerMonth) blocks.push({ type: "page_break" });
      blocks.push({ type: "heading", text: `${months()[m - 1][0].toUpperCase()}${months()[m - 1].slice(1)} ${y}` });
      if (!items.length) {
        blocks.push({ type: "note", text: tx().none });
        continue;
      }
      blocks.push({
        type: "table",
        columns: [
          { title: tx().columnDay, width: 1.1 },
          { title: tx().columnWho, width: 3.2 },
          { title: tx().columnWhat, width: 3 },
        ],
        rows: items.map((a) => {
          const on = a.on as Ymd;
          return [
            `${t().dates.numericShort(on.day, on.month)} ${weekday(on).slice(0, 2)}`,
            a.persons.map((p) => p.name).join(tx().and) + (a.living ? "" : " †"),
            `${a.label}${a.round ? " *" : ""}${a.approximate ? tx().approximately : ""}`,
          ];
        }),
      });
    }
    blocks.push({ type: "note", text: tx().legend });
    return {
      title: tx().calendarTitle(y),
      subtitle: app.tree?.name ?? "",
      blocks,
    };
  }

  async function calendarPdf(print: boolean) {
    working = true;
    try {
      const doc = await calendarDoc();
      if (print) await printPdf(app, doc);
      else await savePdf(app, doc, doc.title);
    } catch (e) {
      error = errorText(e);
    } finally {
      working = false;
    }
  }

  async function calendarIcs() {
    const path = await save({
      defaultPath: `${tx().icsName(app.tree?.name ?? null)}.ics`,
      filters: [{ name: tx().icsFilter, extensions: ["ics"] }],
    });
    if (!path) return;
    try {
      const n = await invoke<number>("calendar_save_ics", {
        path,
        options: {
          filter: $state.snapshot(settings.calendarFilter),
          from_year: now.year,
          remind_days: remindIcs ? 1 : null,
          name: tx().icsName(app.tree?.name ?? null),
        },
      });
      app.notify(tx().icsSaved(n));
    } catch (e) {
      error = errorText(e);
    }
  }

  function toggle(filter: AnniversaryFilter, key: keyof AnniversaryFilter) {
    filter[key] = !filter[key];
  }
</script>

{#snippet item(a: Anniversary, showDay: boolean)}
  <li class:round={a.round} class={a.kind}>
    <span class="when">
      {#if a.days_until !== null}{whenText(a.days_until)}{#if a.on}<small>{t().dates.numericShort(a.on.day, a.on.month)}</small>{/if}
      {:else if showDay}{a.day ? `${a.day}.` : "?"}{/if}
    </span>
    <span class="who">
      {#each a.persons as p, i (p.id)}{#if i > 0}<span class="muted">{tx().and}</span>{/if}<button class="person" onclick={() => go(p.id)}>{p.name}{#if !a.living && i === a.persons.length - 1}<span class="muted" title={tx().deceased}>&nbsp;†</span>{/if}</button>{/each}
    </span>
    <span class="what">
      {a.label}{#if a.round}<span class="badge" title={tx().round}>{tx().roundBadge}</span>{/if}
      <small class="muted">{a.date}{a.approximate ? tx().approximately : ""}{a.divorced ? tx().divorced : ""}</small>
    </span>
  </li>
{/snippet}

{#snippet remindSetting()}
  <label class="remind">
    <input type="checkbox" bind:checked={settings.remind} />
    {tx().remindPrefix}
    <select bind:value={settings.remindDays} disabled={!settings.remind}>
      <option value={0}>{tx().remindToday}</option>
      <option value={3}>{tx().remind3}</option>
      <option value={7}>{tx().remindWeek}</option>
      <option value={14}>{tx().remind14}</option>
      <option value={31}>{tx().remindMonth}</option>
    </select>
  </label>
{/snippet}

{#if remindList}
  <Modal title={tx().remindTitle} {onclose}>
    {@const todays = remindList.filter((a) => a.days_until === 0)}
    {@const later = remindList.filter((a) => (a.days_until ?? 0) > 0)}
    {#if todays.length}
      <h3>{tx().today}</h3>
      <ul class="list">{#each todays as a (a.label + a.persons[0]?.id)}{@render item(a, false)}{/each}</ul>
    {/if}
    {#if later.length}
      <h3>{todays.length ? tx().soon : tx().nearest}</h3>
      <ul class="list">{#each later as a (a.label + a.persons[0]?.id + a.days_until)}{@render item(a, false)}{/each}</ul>
    {/if}
    {#snippet footer()}
      <div class="footer-left">{@render remindSetting()}</div>
      <button onclick={() => (remindList = null)}>{tx().allAnniversaries}</button>
      <button class="primary" onclick={onclose}>{t().common.close}</button>
    {/snippet}
  </Modal>
{:else}
  <Panel title={tx().title} {onclose}>
    <div class="tabs" role="tablist">
      <button role="tab" class:active={tab === "list"} onclick={() => (tab = "list")}>{tx().tabList}</button>
      <button role="tab" class:active={tab === "calendar"} onclick={() => (tab = "calendar")}>{tx().tabCalendar}</button>
      <button role="tab" class:active={tab === "weddings"} onclick={() => (tab = "weddings")}>{tx().tabWeddings}</button>
    </div>
    {#if error}<p class="error">{error}</p>{/if}

    {#if tab === "list"}
      <div class="controls">
        <select bind:value={scope} aria-label={tx().scope}>
          <option value="day">{tx().scopeDay}</option>
          <option value="month">{tx().scopeMonth}</option>
          <option value="upcoming">{tx().scopeUpcoming}</option>
        </select>
        {#if scope !== "upcoming"}<button onclick={() => shift(-1)} title={tx().previous} aria-label={tx().previous}>‹</button>{/if}
        <input type="date" bind:value={date} aria-label={tx().date} />
        {#if scope !== "upcoming"}<button onclick={() => shift(1)} title={tx().next} aria-label={tx().next}>›</button>{/if}
        {#if scope === "upcoming"}
          <select bind:value={upcomingDays} aria-label={tx().days}>
            <option value={7}>{tx().week}</option>
            <option value={30}>{tx().days30}</option>
            <option value={90}>{tx().months3}</option>
            <option value={365}>{tx().year}</option>
          </select>
        {/if}
        <button onclick={() => (date = toIso(today()))}>{tx().todayButton}</button>
      </div>
      <details class="filter">
        <summary>{tx().which}</summary>
        {#each FILTER_KEYS as key (key)}
          <label><input type="checkbox" checked={settings.filter[key]} onchange={() => toggle(settings.filter, key)} /> {tx().filters[key]}</label>
        {/each}
      </details>
      <h3 class="heading">{heading}</h3>
      {#if list === null}
        <p class="muted">{tx().loading}</p>
      {:else if !list.length}
        <p class="muted">{tx().none}</p>
      {:else}
        <ul class="list">
          {#each list as a, i (i)}{@render item(a, scope === "month")}{/each}
        </ul>
        <p class="muted small">{tx().count(list.length)}</p>
      {/if}
      <div class="settings">{@render remindSetting()}</div>
    {:else if tab === "calendar"}
      <div class="ways">
        <section class="way">
          <h4>🖨 {tx().pdfTitle}</h4>
          <label>{tx().yearLabel} <input type="number" bind:value={year} min="1" max="9999" class="year" /></label>
          <label><input type="checkbox" bind:checked={pagePerMonth} /> {tx().pagePerMonth}</label>
          <div class="row">
            <button class="primary" onclick={() => calendarPdf(true)} disabled={working}>{tx().print}</button>
            <button onclick={() => calendarPdf(false)} disabled={working}>{tx().savePdf}</button>
          </div>
        </section>
        <section class="way">
          <h4>📅 {tx().icsTitle}</h4>
          <p class="small muted">{tx().icsHint}</p>
          <label><input type="checkbox" bind:checked={remindIcs} /> {tx().remindDayBefore}</label>
          <div class="row"><button class="primary" onclick={calendarIcs}>{tx().saveIcs}</button></div>
        </section>
      </div>
      <details class="filter">
        <summary>{tx().include} ({FILTER_KEYS.filter((k) => settings.calendarFilter[k]).length}/{FILTER_KEYS.length})</summary>
        {#each FILTER_KEYS as key (key)}
          <label><input type="checkbox" checked={settings.calendarFilter[key]} onchange={() => toggle(settings.calendarFilter, key)} /> {tx().filters[key]}</label>
        {/each}
      </details>
      <p class="small muted">{tx().calendarIntro}</p>
    {:else}
      <p class="muted small">{tx().weddingsHint}</p>
      <table class="weddings">
        <tbody>
          {#each weddingNames() as [years, name] (years)}
            <tr><td class="num">{years}.</td><td>{tx().wedding(name)}</td></tr>
          {/each}
        </tbody>
      </table>
    {/if}
    {#snippet footer()}
      <button class="primary" onclick={onclose}>{t().common.close}</button>
    {/snippet}
  </Panel>
{/if}

<style>
  h3 { margin: 0.6rem 0 0.3rem; font-size: 0.95rem; }
  .heading::first-letter { text-transform: uppercase; }
  .tabs { display: flex; gap: 0.25rem; margin-bottom: 0.75rem; border-bottom: 1px solid var(--border); }
  .tabs button { border: none; border-bottom: 2px solid transparent; border-radius: 0; background: transparent; }
  .tabs button.active { border-bottom-color: var(--accent); font-weight: 600; }
  .controls { display: flex; flex-wrap: wrap; gap: 0.35rem; align-items: center; }
  .filter { margin: 0.5rem 0; }
  .filter label, .way label { display: block; margin: 0.15rem 0; }
  .filter summary { cursor: pointer; color: var(--muted); }
  .list { list-style: none; margin: 0; padding: 0; }
  /* ne baseline: tlačítko se jménem má účaří až na posledním řádku a zalomené jméno by vyjelo nad řádek */
  .list li {
    display: grid; grid-template-columns: 4.5rem 1fr 1fr; gap: 0.5rem; align-items: start;
    padding: 0.35rem 0.25rem; border-bottom: 1px solid var(--border);
  }
  .list li.round .what { font-weight: 600; }
  .when { color: var(--muted); font-variant-numeric: tabular-nums; }
  .when small { display: block; font-size: 0.75rem; }
  .what small { display: block; font-weight: normal; }
  .person { border: none; background: transparent; padding: 0; color: var(--accent); text-align: left; }
  .person:hover { text-decoration: underline; }
  .badge {
    margin-left: 0.4rem; font-size: 0.7rem; padding: 0.05rem 0.35rem; border-radius: 0.3rem;
    background: color-mix(in srgb, var(--accent) 15%, transparent); font-weight: 500;
  }
  .muted { color: var(--muted); }
  .small { font-size: 0.85rem; }
  .error { color: var(--danger); }
  .settings { margin-top: 0.75rem; padding-top: 0.5rem; border-top: 1px solid var(--border); }
  .remind { font-size: 0.85rem; }
  .footer-left { flex: 1; display: flex; align-items: center; }
  .row { display: flex; gap: 0.4rem; margin-top: 0.4rem; }
  .ways { display: grid; grid-template-columns: repeat(auto-fit, minmax(15rem, 1fr)); gap: 0.75rem; margin: 0.4rem 0 0.6rem; }
  .way { border: 1px solid var(--border); border-radius: 0.5rem; padding: 0.6rem 0.8rem; display: flex; flex-direction: column; gap: 0.35rem; }
  .way h4 { margin: 0 0 0.2rem; font-size: 0.95rem; }
  .way .row { margin-top: auto; padding-top: 0.3rem; }
  .year { width: 6rem; }
  .weddings td { padding: 0.15rem 0.5rem; }
  .num { text-align: right; font-variant-numeric: tabular-nums; }
</style>
