// Stránka statistik stažení: čte stats.json z větve „download-stats“
// (zapisuje ho .github/workflows/download-stats.yml) a kreslí grafy.
import { months, shares } from "./podily.js";

(async function () {
  const SOURCE = "https://raw.githubusercontent.com/nethar/atavia/download-stats/stats.json";
  // pro zkoušku lze podstrčit místní soubor: statistiky.html?data=stats.json
  const local = new URLSearchParams(location.search).get("data");
  const url = local && /^[\w./-]+$/.test(local) ? local : SOURCE;
  const meta = document.getElementById("meta");

  let stats;
  try {
    const res = await fetch(url, { cache: "no-store" });
    if (!res.ok) throw new Error(res.status);
    stats = await res.json();
  } catch {
    meta.textContent = "Data zatím nejsou k dispozici. Sběr začne prvním během automatu.";
    return;
  }

  const NS = "http://www.w3.org/2000/svg";
  const num = (n) => n.toLocaleString("cs-CZ");
  const dateFmt = new Intl.DateTimeFormat("cs-CZ", { day: "numeric", month: "numeric", year: "numeric", timeZone: "Europe/Prague" });
  const timeFmt = new Intl.DateTimeFormat("cs-CZ", { day: "numeric", month: "numeric", hour: "2-digit", minute: "2-digit", timeZone: "Europe/Prague" });
  const dayLabel = (d) => dateFmt.format(new Date(`${d}T12:00:00Z`));
  const dayKey = (date) => date.toLocaleDateString("sv-SE", { timeZone: "Europe/Prague" });
  const DAY = 86400000;

  function el(name, attrs = {}, parent) {
    const node = document.createElementNS(NS, name);
    for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, v);
    if (parent) parent.append(node);
    return node;
  }
  function text(parent, x, y, content, attrs = {}) {
    const t = el("text", { x, y, ...attrs }, parent);
    t.textContent = content;
    return t;
  }
  function html(tag, content, parent, attrs = {}) {
    const node = document.createElement(tag);
    if (content !== undefined) node.textContent = content;
    Object.assign(node, attrs);
    if (parent) parent.append(node);
    return node;
  }
  /** „Hezké“ maximum osy a krok mřížky. */
  function niceScale(max) {
    if (max <= 4) return { max: 4, step: 1 };
    const raw = max / 4;
    const mag = 10 ** Math.floor(Math.log10(raw));
    const step = [1, 2, 2.5, 5, 10].map((m) => m * mag).find((s) => s >= raw);
    return { max: Math.ceil(max / step) * step, step };
  }
  /** Bublina s popisem; lines = [[text, barva?], …]. */
  function tooltip(box) {
    const tip = html("div", undefined, box, { className: "tip" });
    return {
      show(evt, lines) {
        tip.replaceChildren();
        lines.forEach(([t, color], i) => {
          const row = html("div", undefined, tip);
          if (color) html("i", undefined, row).style.cssText = `display:inline-block;width:.6rem;height:.6rem;border-radius:2px;margin-right:.35rem;background:${color}`;
          html(i ? "span" : "b", t, row);
        });
        tip.style.display = "block";
        const r = box.getBoundingClientRect();
        let x = evt.clientX - r.left + 14;
        if (x + tip.offsetWidth > r.width) x = evt.clientX - r.left - tip.offsetWidth - 14;
        tip.style.left = `${Math.max(0, x)}px`;
        tip.style.top = `${Math.max(0, evt.clientY - r.top - tip.offsetHeight - 10)}px`;
      },
      hide() {
        tip.style.display = "none";
      },
    };
  }

  const versions = stats.versions;
  const newest = [...versions].reverse();
  const start = stats.start ? new Date(stats.start) : new Date();

  // --- záhlaví a dlaždice ---
  meta.textContent = `Sběr od ${dateFmt.format(start)}, poslední souhrn ${timeFmt.format(new Date(stats.updated))}.`;
  const since = (days) => dayKey(new Date(Date.now() - days * DAY));
  const sumDays = (obj, days) => Object.entries(obj).filter(([d]) => d > since(days)).reduce((s, [, n]) => s + n, 0);
  const downloadsByDay = {};
  for (const v of versions) for (const [d, n] of Object.entries(v.daily)) downloadsByDay[d] = (downloadsByDay[d] ?? 0) + n;
  /** Stažení verze za posledních 24 hodin: rozdíl proti poslednímu zápisu před 24 hodinami
   *  (bez něj proti počtu při zapnutí sběru, který nemá den, stejně jako u počtů po dnech). */
  const cutoff = Date.now() - DAY;
  const last24 = (v) => {
    const before = v.series.filter(([t]) => Date.parse(t) <= cutoff).at(-1);
    const base = before ? before[1] : v.before ?? 0;
    return Math.max(0, v.total - base);
  };
  const downloads24 = versions.reduce((s, v) => s + last24(v), 0);
  const tiles = document.getElementById("tiles");
  const tile = (value, label) => {
    const t = html("div", undefined, tiles, { className: "tile" });
    html("b", value, t);
    html("span", label, t);
  };
  if (newest[0]) tile(num(newest[0].total), `stažení nejnovější verze ${newest[0].version}`);
  tile(num(downloads24), "stažení za posledních 24 hodin");
  tile(num(sumDays(downloadsByDay, 7)), "stažení za posledních 7 dní");
  tile(num(Math.round(sumDays(stats.checks, 7) / 7)), "spuštění programu denně (průměr 7 dní)");

  // --- sloupcové grafy po dnech ---
  // Data se drží celá, stránka ale ukazuje jen poslední období (volí se tlačítky nad grafem);
  // delší období sčítá po týdnech nebo měsících, aby sloupců nebylo stovky.
  const hourly = stats.hourly ?? {}; // starší stats.json hodinové kontroly nemá
  const allDays = [downloadsByDay, stats.checks, hourly].flatMap((o) => Object.keys(o)).sort();
  const firstDay = allDays[0] ?? dayKey(start);
  const today = dayKey(new Date());
  const spanDays = Math.round((Date.parse(`${today}T12:00:00Z`) - Date.parse(`${firstDay}T12:00:00Z`)) / DAY) + 1;
  const RANGES = [
    { days: 30, label: "30 dní" },
    { days: 90, label: "90 dní" },
    { days: 365, label: "rok" },
    { days: Infinity, label: "vše" },
  ];
  // nabídnou se jen délky, které ukážou víc než předchozí
  const ranges = RANGES.filter((r, i) => i === 0 || spanDays > RANGES[i - 1].days);
  /** Úseky grafu za posledních `limit` dní: { label, short, days: [YYYY-MM-DD…] }. */
  function buckets(limit) {
    const days = [];
    for (let t = Math.max(Date.parse(`${firstDay}T12:00:00Z`), Date.parse(`${today}T12:00:00Z`) - (Math.min(limit, 1e5) - 1) * DAY); dayKey(new Date(t)) <= today; t += DAY)
      days.push(dayKey(new Date(t)));
    const unit = days.length > 730 ? "month" : days.length > 120 ? "week" : "day";
    if (unit === "day") return days.map((d) => ({ label: dayLabel(d), short: dayLabel(d).replace(/\s?\d{4}$/, ""), days: [d] }));
    const out = [];
    for (const d of days) {
      let key = d.slice(0, 7);
      if (unit === "week") {
        const dow = (new Date(`${d}T12:00:00Z`).getUTCDay() + 6) % 7; // pondělí = 0
        key = dayKey(new Date(Date.parse(`${d}T12:00:00Z`) - dow * DAY));
      }
      if (out.at(-1)?.key !== key) out.push({ key, days: [] });
      out.at(-1).days.push(d);
    }
    for (const b of out) {
      if (unit === "month") {
        const [y, m] = b.key.split("-");
        b.label = `${Number(m)}/${y}`;
        b.short = b.label;
      } else {
        b.label = `týden od ${dayLabel(b.days[0])}`;
        b.short = dayLabel(b.days[0]).replace(/\s?\d{4}$/, "");
      }
    }
    return out;
  }
  function barChart(box, items, valueOf, detailOf) {
    box.replaceChildren();
    const W = 900, H = 240, L = 44, R = 8, T = 10, B = 26;
    const svg = el("svg", { viewBox: `0 0 ${W} ${H}`, role: "img" }, box);
    const values = items.map(valueOf);
    const { max, step } = niceScale(Math.max(1, ...values));
    const y = (v) => T + (H - T - B) * (1 - v / max);
    for (let v = 0; v <= max; v += step) {
      el("line", { x1: L, x2: W - R, y1: y(v), y2: y(v), stroke: "var(--grid)" }, svg);
      text(svg, L - 6, y(v) + 4, num(v), { "text-anchor": "end" });
    }
    const slot = (W - L - R) / items.length;
    const bw = Math.max(2, Math.min(28, slot - 2));
    const labelEvery = Math.ceil(items.length / 10);
    const tip = tooltip(box);
    items.forEach((b, i) => {
      const x = L + i * slot + (slot - bw) / 2;
      const v = values[i];
      if (v > 0) {
        const h = Math.max(1, H - B - y(v));
        const r = Math.min(4, bw / 2, h);
        // zaoblený jen horní konec, dole sedí na ose
        el("path", {
          d: `M${x},${H - B} v${-(h - r)} q0,${-r} ${r},${-r} h${bw - 2 * r} q${r},0 ${r},${r} v${h - r} z`,
          fill: "var(--bar)",
        }, svg);
      }
      if (i % labelEvery === 0) text(svg, L + i * slot + slot / 2, H - 8, b.short, { "text-anchor": "middle" });
      const hit = el("rect", { x: L + i * slot, y: T, width: slot, height: H - T - B, fill: "transparent" }, svg);
      hit.addEventListener("mousemove", (e) => tip.show(e, [[`${b.label}: ${num(v)}`], ...detailOf(b)]));
      hit.addEventListener("mouseleave", () => tip.hide());
    });
  }
  const sumOver = (obj, b) => b.days.reduce((s, d) => s + (obj[d] ?? 0), 0);
  const dailyCharts = [
    ["daily", (b) => sumOver(downloadsByDay, b), (b) =>
      newest.map((v) => [v, sumOver(v.daily, b)]).filter(([, n]) => n).slice(0, 8).map(([v, n]) => [`verze ${v.version}: ${num(n)}`])],
    ["checks", (b) => sumOver(stats.checks, b), () => []],
    ["hourly", (b) => sumOver(hourly, b), () => []],
  ].map(([id, valueOf, detailOf]) => {
    const box = document.getElementById(id);
    const picker = html("div", undefined, undefined, { className: "range" });
    box.before(picker);
    const draw = (range) => {
      picker.querySelectorAll("button").forEach((btn) => btn.setAttribute("aria-pressed", btn.dataset.days === String(range.days)));
      barChart(box, buckets(range.days), valueOf, detailOf);
    };
    if (ranges.length > 1)
      for (const r of ranges) {
        const btn = html("button", r.label, picker, { type: "button" });
        btn.dataset.days = String(r.days);
        btn.addEventListener("click", () => draw(r));
      }
    return draw;
  });
  dailyCharts.forEach((draw) => draw(ranges[0]));

  // --- podíly verzí, systémů a druhů instalace (?dotazy= podstrčí místní soubor) ---
  {
    const file = new URLSearchParams(location.search).get("dotazy");
    const section = document.getElementById("podily");
    const loaded = new Map();
    const month = (m) => {
      const url = file && /^[\w./-]+$/.test(file) ? file : `soubory/dotazy-${m}.json`;
      if (!loaded.has(m)) loaded.set(m, fetch(url).then((r) => (r.ok ? r.json() : {})).catch(() => ({})));
      return loaded.get(m);
    };
    const COLUMNS = { version: "Verze", system: "Systém", kind: "Druh instalace" };
    const SYSTEMS = { "windows-x86_64": "Windows 64bit", "windows-x86": "Windows 32bit", "macos-aarch64": "Mac Apple", "macos-x86_64": "Mac Intel", "linux-x86_64": "Linux" };
    const KINDS = { setup: "instalátor", msi: "instalátor MSI", portable: "přenosná", app: "aplikace", deb: ".deb", rpm: ".rpm", appimage: "AppImage", other: "jiná" };
    const label = (k, v) => (v === "?" ? "neznámé" : (k === "system" ? SYSTEMS[v] : k === "kind" ? KINDS[v] : v) ?? v);
    const percent = (n, all) => (all ? `${((100 * n) / all).toLocaleString("cs-CZ", { maximumFractionDigits: 1 })} %` : "–");
    const table = document.getElementById("podily-tabulka");
    const by = new Set(["version"]);
    let limit = 7;
    let turn = 0;
    const draw = async () => {
      const mine = ++turn;
      const from = since(limit);
      const days = Object.assign({}, ...(await Promise.all(months(from, today).map(month))));
      if (mine !== turn) return; // mezitím se zvolilo něco jiného
      const fields = Object.keys(COLUMNS).filter((k) => by.has(k));
      const data = shares(days, stats.checks, hourly, from, fields);
      // bez dat se oddíl neukáže, po přepnutí na kratší období ale zůstane
      if (data) section.hidden = false;
      for (const b of section.querySelectorAll(".range button"))
        b.setAttribute("aria-pressed", b.dataset.by ? by.has(b.dataset.by) : b.dataset.days === String(limit));
      document.getElementById("podily-od").textContent = data ? `Od ${dayLabel(data.since)} do teď.` : "V tomhle období nic.";
      table.replaceChildren();
      if (!data) return;
      const head = html("tr", undefined, html("thead", undefined, table));
      for (const k of fields) html("th", COLUMNS[k], head, { className: "text" });
      for (const h of ["Podíl na spuštěních", "Spuštění", "Podíl na práci", "Hodiny práce", "Práce na spuštění"])
        html("th", h, head, { className: "number" });
      const body = html("tbody", undefined, table);
      for (const r of data.rows) {
        const row = html("tr", undefined, body);
        if (r.older) html("td", "starší verze", row, { colSpan: fields.length, className: "text" });
        else for (const k of fields) html("td", label(k, r[k]), row, { className: "text" });
        const perStart = r.starts ? `${Math.round((60 * r.hours) / r.starts)} min` : "–";
        for (const c of [percent(r.starts, data.starts), num(r.starts), percent(r.hours, data.hours), num(r.hours), perStart]) html("td", c, row, { className: "number" });
      }
    };
    const box = table.parentElement;
    const buttons = (title, items, onClick) => {
      const picker = html("div", undefined, undefined, { className: "range" });
      html("span", title, picker);
      for (const [key, value, text] of items) {
        const btn = html("button", text, picker, { type: "button" });
        btn.dataset[key] = value;
        btn.addEventListener("click", () => {
          onClick(value);
          draw();
        });
      }
      box.before(picker);
    };
    buttons("Období:", [1, 7, 30, 90, 365].map((n) => ["days", String(n), n === 1 ? "dnes" : n === 365 ? "rok" : `${n} dní`]), (n) => (limit = Number(n)));
    buttons("Rozdělit podle:", Object.entries(COLUMNS).map(([k, t]) => ["by", k, t.toLowerCase()]), (k) => {
      if (!by.delete(k)) by.add(k);
      if (!by.size) by.add(k); // aspoň podle něčeho
    });
    await draw();
  }

  /** Tlačítko pod seznamem, které ukáže další řádky. */
  function moreButton(parent, label, onClick) {
    const btn = html("button", label, html("p", undefined, parent, { className: "more" }), { type: "button", className: "button secondary" });
    btn.addEventListener("click", onClick);
    return btn;
  }

  // --- stažení po verzích (vodorovné sloupce, nejnovější nahoře) ---
  const perVersion = (showAll) => {
    const section = document.getElementById("perVersion");
    section.replaceChildren();
    const box = html("div", undefined, section, { className: "chart" });
    const SHOW = showAll ? Infinity : 15;
    const shown = newest.slice(0, SHOW);
    const rest = newest.slice(SHOW);
    const rows = shown.map((v, i) => ({ label: `${v.version}`, total: v.total, day: last24(v), v, recent: i < 3 }));
    const legend = html("div", undefined, box, { className: "legend" });
    for (const [color, label] of [["var(--s1)", "tři nejnovější verze"], ["var(--older)", "starší verze"], ["var(--s2)", "z toho za posledních 24 hodin"]]) {
      const item = html("span", undefined, legend);
      html("i", undefined, item).style.background = color;
      item.append(label);
    }
    const ROW = 26, L = 110, R = 120, T = 4, W = 900;
    const H = T + rows.length * ROW + 22;
    const svg = el("svg", { viewBox: `0 0 ${W} ${H}`, role: "img" }, box);
    const { max, step } = niceScale(Math.max(1, ...rows.map((r) => r.total)));
    const x = (v) => L + (W - L - R) * (v / max);
    const bottom = T + rows.length * ROW;
    for (let v = 0; v <= max; v += step) {
      el("line", { x1: x(v), x2: x(v), y1: T, y2: bottom, stroke: "var(--grid)" }, svg);
      text(svg, x(v), bottom + 16, num(v), { "text-anchor": "middle" });
    }
    const tip = tooltip(box);
    rows.forEach((r, i) => {
      const y0 = T + i * ROW;
      const bh = ROW - 8;
      text(svg, L - 10, y0 + ROW / 2 + 4, r.label, { "text-anchor": "end", class: r.recent ? "label" : "" });
      if (r.total > 0) el("rect", { x: L, y: y0 + 4, width: Math.max(2, x(r.total) - L), height: bh, rx: 3, fill: r.recent ? "var(--s1)" : "var(--older)" }, svg);
      if (r.day > 0) el("rect", { x: L, y: y0 + 4 + bh - 5, width: Math.max(2, x(r.day) - L), height: 5, rx: 2, fill: "var(--s2)" }, svg);
      const note = r.day > 0 ? `${num(r.total)}  (+${num(r.day)} za 24 h)` : num(r.total);
      text(svg, x(r.total) + 8, y0 + ROW / 2 + 4, note, { class: "label" });
      const hit = el("rect", { x: 0, y: y0, width: W, height: ROW, fill: "transparent" }, svg);
      const lines = r.v
        ? [[`verze ${r.v.version}`], [`vydána ${timeFmt.format(new Date(r.v.released))}`], [`stažení celkem: ${num(r.total)}`], [`za posledních 24 hodin: ${num(r.day)}`]]
        : [[r.label], [`stažení celkem: ${num(r.total)}`], [`za posledních 24 hodin: ${num(r.day)}`]];
      hit.addEventListener("mousemove", (e) => tip.show(e, lines));
      hit.addEventListener("mouseleave", () => tip.hide());
    });
    // starší verze se do grafu nesčítají: jejich součet by měřítko zploštil
    if (rest.length) moreButton(section, `Zobrazit i starší verze (${num(rest.length)})`, () => perVersion(true));
  };
  perVersion(false);

  // --- tabulka verzí (po dávkách, nejnovější nahoře) ---
  {
    const table = document.getElementById("table");
    const head = html("tr", undefined, html("thead", undefined, table));
    for (const h of ["Verze", "Vydáno", "Celkem", "Windows", "Linux", "macOS", "Nové instalace", "Přenosná", "Aktualizace", "Z Cloudflare", "Za 1 den", "Za 3 dny", "Za 7 dní", "Nejvíc za den"])
      html("th", h, head);
    const body = html("tbody", undefined, table);
    const within = (v, n) => {
      const released = Date.parse(v.released);
      if (Date.now() - released < n * DAY) return "–";
      const pt = v.series.filter(([t]) => Date.parse(t) - released <= n * DAY).at(-1);
      return num(pt?.[1] ?? 0);
    };
    const addRow = (v) => {
      const winUpdate = v.winUpdate ?? 0, linuxUpdate = v.linuxUpdate ?? 0;
      const updates = winUpdate + linuxUpdate + v.macUpdate;
      const row = html("tr", undefined, body);
      const best = Object.entries(v.daily).sort((a, b) => b[1] - a[1])[0];
      [
        v.version,
        timeFmt.format(new Date(v.released)),
        num(v.total) + (v.before ? "*" : ""),
        num(v.windows + winUpdate),
        num(v.linux + linuxUpdate),
        num(v.macos + v.macUpdate),
        v.split ? num(v.total - updates - (v.portable ?? 0)) : "–",
        v.portable == null ? "–" : num(v.portable),
        v.split ? num(updates) : "–",
        v.domain == null ? "–" : num(v.domain),
        within(v, 1),
        within(v, 3),
        within(v, 7),
        best ? `${num(best[1])} (${dayLabel(best[0])})` : "–",
      ].forEach((c) => html("td", c, row));
    };
    const FIRST = 20, MORE = 50;
    let count = 0;
    const wrap = table.closest(".tablewrap");
    const show = (n) => {
      newest.slice(count, count + n).forEach(addRow);
      count = Math.min(newest.length, count + n);
      wrap.nextElementSibling?.classList.contains("more") && wrap.nextElementSibling.remove();
      const left = newest.length - count;
      if (left > 0) {
        const p = html("p", undefined, undefined, { className: "more" });
        wrap.after(p);
        const next = html("button", `Zobrazit dalších ${num(Math.min(MORE, left))}`, p, { type: "button", className: "button secondary" });
        next.addEventListener("click", () => show(MORE));
        if (left > MORE) {
          const all = html("button", `Všechny (${num(newest.length)})`, p, { type: "button", className: "button secondary" });
          all.addEventListener("click", () => show(left));
        }
      }
    };
    show(FIRST);
    if (!versions.length) html("td", "Zatím žádná data.", html("tr", undefined, body), { colSpan: 14 });
  }
})();
