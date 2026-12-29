// Kalendář pro výběr přesného data. Počítá se v gregoriánském kalendáři i pro roky
// před jeho zavedením (jako GEDCOM bez označení kalendáře), bez omezení roku.

export interface Ymd {
  year: number;
  month: number;
  day: number;
}

export function daysInMonth(year: number, month: number): number {
  if (month === 2) return (year % 4 === 0 && year % 100 !== 0) || year % 400 === 0 ? 29 : 28;
  return [4, 6, 9, 11].includes(month) ? 30 : 31;
}

/** Den v týdnu 1. dne měsíce, 0 = pondělí (Zellerova kongruence, platí pro každý rok). */
export function firstWeekday(year: number, month: number): number {
  const m = month < 3 ? month + 12 : month;
  const y = month < 3 ? year - 1 : year;
  const k = ((y % 100) + 100) % 100;
  const j = Math.floor(y / 100);
  const h = (1 + Math.floor((13 * (m + 1)) / 5) + k + Math.floor(k / 4) + Math.floor(j / 4) + 5 * j) % 7;
  // h: 0 = sobota, 1 = neděle, 2 = pondělí …
  return (h + 5) % 7;
}

/** Rok, měsíc a den z textu pole (i neúplného: „okolo 1850“, „6.1917“), pro otevření kalendáře. */
export function guessFromText(written: string): { year: number; month: number; day: number | null } | null {
  // nečitelná číslice roku („28.4.19xx“): kalendář se otevře na začátku možných let
  const text = written.replace(/\b[12][\dx?]{3}/gi, (y) => y.replace(/\D/g, "0"));
  const full = /(\d{1,2})\s*\.\s*(\d{1,2})\s*\.\s*(\d{1,4})/.exec(text);
  if (full) {
    const [day, month, year] = [Number(full[1]), Number(full[2]), Number(full[3])];
    if (month >= 1 && month <= 12 && year >= 1) return { year, month, day: day >= 1 && day <= daysInMonth(year, month) ? day : null };
  }
  const monthYear = /(?:^|[^\d.])(\d{1,2})\s*\.\s*(\d{3,4})\b/.exec(text);
  if (monthYear) {
    const [month, year] = [Number(monthYear[1]), Number(monthYear[2])];
    if (month >= 1 && month <= 12) return { year, month, day: null };
  }
  const year = /\b(\d{3,4})\b/.exec(text);
  if (year) return { year: Number(year[1]), month: 1, day: null };
  return null;
}

/** Zápis vybraného data do pole: „12.3.1890“. */
export function formatDate(d: Ymd): string {
  return `${d.day}.${d.month}.${d.year}`;
}
