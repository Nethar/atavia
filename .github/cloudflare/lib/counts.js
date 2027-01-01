// Počítadlo v úložišti R2: kolikrát se co stáhlo, po dnech. Ukládají se jen čísla, žádné údaje o lidech.
//   pocty/<den>/<název>/<díl>   počet za den; díly jsou proto, aby si souběžná stažení nepřekážela
//   souhrn.json                 { <den>: { <název>: počet } } za uzavřené dny, doplňuje se při čtení
const SHARDS = 8;
const FIRST_DAY = "2027-01-01";
const SUMMARY = "souhrn.json";

/** Den v českém čase (YYYY-MM-DD). */
export const dayOf = (date) => date.toLocaleDateString("sv-SE", { timeZone: "Europe/Prague" });

const nextDay = (day) => new Date(Date.parse(`${day}T12:00:00Z`) + 86400000).toISOString().slice(0, 10);

/**
 * Připočte jedničku k dnešnímu dni. Zapisuje se jen tehdy, když číslo mezitím nikdo nezměnil (etag je
 * otisk obsahu), jinak znovu.
 */
export async function count(bucket, name, now = new Date()) {
  for (let attempt = 0; attempt < 6; attempt++) {
    const key = `pocty/${dayOf(now)}/${name}/${Math.floor(Math.random() * SHARDS)}`;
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

/** Počty po dnech: { <den>: { <název>: počet } }, jen dny, kdy se něco stáhlo. */
export async function countsByDay(bucket, now = new Date()) {
  const stored = await bucket.get(SUMMARY);
  const { until = null, days = {} } = stored ? JSON.parse(await stored.text()) : {};
  const today = dayOf(now);
  // včerejšek se uzavře až zítra: zápis z posledních vteřin dne mohl ještě běžet
  const closed = dayOf(new Date(now.getTime() - 2 * 86400000));
  let last = until;
  for (let day = until ? nextDay(until) : FIRST_DAY; day <= today; day = nextDay(day)) {
    const sums = {};
    for (const o of await list(bucket, `pocty/${day}/`)) {
      const name = o.key.split("/")[2];
      sums[name] = (sums[name] ?? 0) + Number(o.customMetadata?.n ?? 0);
    }
    if (day === FIRST_DAY) {
      // první den se počítalo ještě bez dne: pocty/<název>/<díl>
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
    await bucket.put(SUMMARY, JSON.stringify({ until: last, days: done }));
  }
  return days;
}
