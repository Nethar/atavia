// Připomenutí okna Podpořte Atavii: poprvé po třech měsících používání,
// pak vždy po dalších třech měsících. Volba „už nezobrazovat“ záměrně není.
const KEY = "support.reminder";
/** Odstup připomenutí ve dnech (přibližně čtvrt roku). */
export const INTERVAL_DAYS = 91;
const DAY = 24 * 60 * 60 * 1000;

interface ReminderState {
  /** Kdy byl program poprvé spuštěn (ms). */
  first: number;
  /** Kdy se okno naposledy ukázalo (ms). */
  last?: number;
}

function load(): ReminderState | null {
  try {
    const s = JSON.parse(localStorage.getItem(KEY) ?? "null");
    return s && typeof s.first === "number" ? s : null;
  } catch {
    return null;
  }
}

/**
 * Je čas ukázat okno? Při prvním spuštění si zapamatuje datum
 * (v testech ovládání ne, aby připomenutí nepřekáželo).
 */
export function reminderDue(now = Date.now(), remember = true): boolean {
  const s = load();
  if (!s) {
    if (remember) localStorage.setItem(KEY, JSON.stringify({ first: now }));
    return false;
  }
  return now - (s.last ?? s.first) >= INTERVAL_DAYS * DAY;
}

/** Okno se ukázalo (samo nebo z nabídky): další připomenutí až za tři měsíce. */
export function markShown(now = Date.now()) {
  const s = load();
  localStorage.setItem(KEY, JSON.stringify({ first: s?.first ?? now, last: now }));
}

/** Datum prvního spuštění z dřívějšího uložení v rozhraní (ms), je-li známé. */
export function firstRunHint(): number | null {
  return load()?.first ?? null;
}
