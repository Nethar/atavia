// Zápis a čtení zeměpisných souřadnic.

/**
 * Přečte souřadnice z textu: „49.8347, 18.282“, „49,8347 18,282“,
 * „49.8814361N, 16.4130944E“ (mapy.com), „49°50'05" N, 18°16'55" E“ i „N 49°50.083' E 18°16.917'“.
 * Vrátí null, když text souřadnice neobsahuje nebo jsou mimo rozsah.
 */
export function parseCoords(text: string): { lat: number; lon: number } | null {
  const s = text.trim().toUpperCase().replace(/[′’]/g, "'").replace(/[″”]/g, '"');
  if (!s) return null;
  // desetinná čísla oddělená čárkou, středníkem nebo mezerou (desetinná čárka jen bez mezery za ní)
  const plain = s.match(/^(-?\d+(?:[.,]\d+)?)\s*[;,]?\s+(-?\d+(?:[.,]\d+)?)$|^(-?\d+(?:\.\d+)?)\s*[,;]\s*(-?\d+(?:\.\d+)?)$/);
  if (plain) {
    const a = num(plain[1] ?? plain[3]);
    const b = num(plain[2] ?? plain[4]);
    return check(a, b);
  }
  // desetinná čísla s polokoulí bez značky stupňů: „49.8814361N, 16.4130944E“ z mapy.com
  const number = String.raw`(\d+(?:[.,]\d+)?)`;
  const north = "([NSJ])";
  const east = "([EWVZ])";
  const after = s.match(new RegExp(`^${number}\\s*${north}[\\s,;]*${number}\\s*${east}$`));
  if (after) return check(signed(after[1], after[2]), signed(after[3], after[4]));
  const before = s.match(new RegExp(`^${north}\\s*${number}[\\s,;]*${east}\\s*${number}$`));
  if (before) return check(signed(before[2], before[1]), signed(before[4], before[3]));
  // stupně, minuty, vteřiny s polokoulí před číslem nebo za ním
  const part = /([NSEWSJVZ])?\s*(\d+(?:[.,]\d+)?)\s*°\s*(?:(\d+(?:[.,]\d+)?)\s*'\s*)?(?:(\d+(?:[.,]\d+)?)\s*"\s*)?([NSEWSJVZ])?/g;
  const found: { value: number; hemi: string }[] = [];
  for (const m of s.matchAll(part)) {
    const value = num(m[2]) + num(m[3] ?? "0") / 60 + num(m[4] ?? "0") / 3600;
    found.push({ value, hemi: (m[1] ?? m[5] ?? "").replace("J", "S").replace("V", "E").replace("Z", "W") });
    if (found.length === 2) break;
  }
  if (found.length !== 2) return null;
  let [a, b] = found;
  if (a.hemi === "E" || a.hemi === "W") [a, b] = [b, a];
  const lat = a.hemi === "S" ? -a.value : a.value;
  const lon = b.hemi === "W" ? -b.value : b.value;
  return check(lat, lon);
}

/** Jih a západ (S, J, W, Z) jsou záporné. */
function signed(value: string, hemi: string): number {
  return "SJWZ".includes(hemi) ? -num(value) : num(value);
}

function num(s: string): number {
  return Number(s.replace(",", "."));
}

function check(lat: number, lon: number) {
  if (!Number.isFinite(lat) || !Number.isFinite(lon)) return null;
  if (Math.abs(lat) > 90 || Math.abs(lon) > 180) return null;
  return { lat, lon };
}

/** Souřadnice pro zobrazení a úpravy: „49.83470, 18.28200“. */
export function formatCoords(lat: number | null, lon: number | null): string {
  if (lat === null || lon === null) return "";
  return `${round(lat)}, ${round(lon)}`;
}

function round(v: number): string {
  return String(Math.round(v * 100000) / 100000);
}
