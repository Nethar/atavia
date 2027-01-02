// Počítadlo v úložišti R2: kolikrát se co stáhlo, po dnech. Ukládají se jen součty, žádné údaje o lidech.
//   pocty/<den>/<název>/<díl>    stažení souborů; díly jsou proto, aby si souběžná stažení nepřekážela
//   dotazy/<den>/<název>/<díl>   dotazy programu na novou verzi
//   souhrn/<co>.json             { until, days: { <den>: { <název>: počet } } } za uzavřené dny, doplňuje se
//                                při čtení; stažení jsou v jednom (pocty), dotazy po měsících (dotazy-2027-01)
const SHARDS = 8;
const FIRST_DAY = "2027-01-01";

/** Den v českém čase (YYYY-MM-DD). */
export const dayOf = (date) => date.toLocaleDateString("sv-SE", { timeZone: "Europe/Prague" });

const nextDay = (day) => new Date(Date.parse(`${day}T12:00:00Z`) + 86400000).toISOString().slice(0, 10);

/**
 * Připočte jedničku k dnešnímu dni. Zapisuje se jen tehdy, když číslo mezitím nikdo nezměnil (etag je
 * otisk obsahu), jinak znovu.
 */
export async function count(bucket, name, { folder = "pocty", now = new Date() } = {}) {
  for (let attempt = 0; attempt < 6; attempt++) {
    const key = `${folder}/${dayOf(now)}/${name}/${Math.floor(Math.random() * SHARDS)}`;
    try {
      const old = await bucket.head(key);
      const n = String(Number(old?.customMetadata?.n ?? 0) + 1);
      const onlyIf = old ? { etagMatches: old.etag } : new Headers({ "If-None-Match": "*" });
      if (await bucket.put(key, n, { customMetadata: { n }, onlyIf })) return true;
    } catch {
      // úložiště odmítá rychlé zápisy do stejného souboru: za chvíli znovu
    }
    await new Promise((r) => setTimeout(r, 200 * (attempt + 1) * Math.random()));
  }
  return false;
}

/** Všechny soubory úložiště, jejichž název začíná `prefix`. */
export async function list(bucket, prefix) {
  const all = [];
  let cursor;
  do {
    const page = await bucket.list({ prefix, cursor, include: ["customMetadata"] });
    all.push(...page.objects);
    cursor = page.truncated ? page.cursor : undefined;
  } while (cursor);
  return all;
}

/** Počty složky `folder` po dnech od `from` do `to` včetně; `summary` = souhrn uzavřených dnů tohoto rozsahu. */
async function countsByDay(bucket, folder, summary, from, to, now) {
  const key = `souhrn/${summary}.json`;
  const stored = await bucket.get(key);
  const { until = null, days = {} } = stored ? JSON.parse(await stored.text()) : {};
  // včerejšek se uzavře až zítra: zápis z posledních vteřin dne mohl ještě běžet
  const closed = dayOf(new Date(now.getTime() - 2 * 86400000));
  let last = until;
  for (let day = until ? nextDay(until) : from; day <= to; day = nextDay(day)) {
    const found = await list(bucket, `${folder}/${day}/`);
    const sums = {};
    for (const o of found) {
      const name = o.key.split("/")[2];
      sums[name] = (sums[name] ?? 0) + Number(o.customMetadata?.n ?? 0);
    }
    if (folder === "pocty" && day === FIRST_DAY) {
      // první dny se počítalo ještě bez dne: pocty/<název>/<díl>
      for (const o of [...(await list(bucket, "pocty/Atavia")), ...(await list(bucket, "pocty/update_"))]) {
        const name = o.key.split("/")[1];
        sums[name] = (sums[name] ?? 0) + Number(o.customMetadata?.n ?? 0);
      }
    }
    if (day <= closed) last = day;
    if (Object.keys(sums).length) days[day] = sums;
  }
  if (last !== until) {
    const done = Object.fromEntries(Object.entries(days).filter(([day]) => day <= last));
    await bucket.put(key, JSON.stringify({ until: last, days: done }));
  }
  return days;
}

/** Stažení souborů po dnech od začátku: { <den>: { <název>: počet } }, jen dny, kdy se něco stáhlo. */
export const downloadsByDay = (bucket, now = new Date()) =>
  countsByDay(bucket, "pocty", "pocty", FIRST_DAY, dayOf(now), now);

/** Dotazy programu po dnech v měsíci `month` (YYYY-MM); null = měsíc, ve kterém se nepočítalo. */
export async function queriesByDay(bucket, month, now = new Date()) {
  const today = dayOf(now);
  if (!/^\d{4}-(0[1-9]|1[0-2])$/.test(month) || month < FIRST_DAY.slice(0, 7) || month > today.slice(0, 7)) return null;
  const [y, m] = month.split("-").map(Number);
  const end = new Date(Date.UTC(y, m, 0)).toISOString().slice(0, 10);
  return countsByDay(bucket, "dotazy", `dotazy-${month}`, `${month}-01`, end < today ? end : today, now);
}
