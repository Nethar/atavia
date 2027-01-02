// Podíly verzí, systémů a druhů instalace na spuštěních a hodinách práce (statistiky.js). Vlastní doména počítá
// dotazy programu podle nich; verze, které to o sobě ještě neposílají, se dopočítají rozdílem proti GitHubu.

/** Měsíce (YYYY-MM) od dne `from` do dne `to`, nejdřív ten, kdy se začalo počítat. */
export function months(from, to) {
  const out = [];
  let [y, m] = (from < "2027-01" ? "2027-01" : from).split("-").map(Number);
  for (; `${y}-${String(m).padStart(2, "0")}` <= to.slice(0, 7); m === 12 ? (y++, (m = 1)) : m++)
    out.push(`${y}-${String(m).padStart(2, "0")}`);
  return out;
}

const parts = (v) => (v === "?" ? [0, 0, 0] : v.split(".").map(Number));
/** Porovná čísla verzí, novější dřív. */
export function newerFirst(a, b) {
  const [x, y] = [parts(a), parts(b)];
  return y[0] - x[0] || y[1] - x[1] || y[2] - x[2];
}

/**
 * Součty od dne `from` včetně, sloučené podle údajů `by` (z version, system, kind):
 * { since, rows: [{ version, system, kind, starts, hours }], starts, hours }.
 * `days` = počty z vlastní domény, `checks` a `hourly` = počty z GitHubu po dnech. Sčítá se až ode dne, kdy
 * se program poprvé ozval (`since`); bez něj null. Řádek `older` = verze, které tam o sobě nic neposílají.
 */
export function shares(days, checks, hourly, from, by) {
  const first = Object.keys(days).filter((d) => d >= from).sort()[0];
  if (!first) return null;
  const rows = new Map();
  let starts = 0;
  let hours = 0;
  for (const [day, counts] of Object.entries(days)) {
    if (day < first) continue;
    for (const [name, c] of Object.entries(counts)) {
      const [what, version, system, kind] = name.split("|");
      const all = { version, system, kind };
      const key = by.map((k) => all[k]).join("|");
      if (!rows.has(key)) rows.set(key, { ...Object.fromEntries(by.map((k) => [k, all[k]])), starts: 0, hours: 0 });
      const row = rows.get(key);
      if (what === "start") {
        row.starts += c;
        starts += c;
      } else {
        row.hours += c / 2;
        hours += c / 2;
      }
    }
  }
  const total = (perDay) => Object.entries(perDay).reduce((s, [d, c]) => s + (d >= first ? c : 0), 0);
  // souhrn z GitHubu je až o tři hodiny starší, rozdíl proto může vyjít i záporný
  const older = { older: true, starts: Math.max(0, total(checks) - starts), hours: Math.max(0, total(hourly) - hours) };
  const list = [...rows.values()].sort(
    (a, b) => (by.includes("version") ? newerFirst(a.version, b.version) : 0) || b.starts - a.starts || b.hours - a.hours,
  );
  if (older.starts || older.hours) list.push(older);
  return { since: first, rows: list, starts: starts + older.starts, hours: hours + older.hours };
}
