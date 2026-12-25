// Zápis z pramene v rozepsaném formuláři: jeden zápis může být u víc událostí téže osoby
// (narození a křest). Tady se uložený zápis promítne do seznamů citací jednotlivých údajů.
import type { Citation } from "../../types";

/** Číslo nového sdíleného zápisu. Volí ho okno, aby opakované uložení rozepsané karty nic
 *  nezdvojilo; je tak velké, že se nepotká s čísly přidělenými jádrem. */
export function newShare(): number {
  return Date.now() * 1000 + Math.floor(Math.random() * 1000);
}

/** Podle čeho se pozná tentýž zápis u jiného údaje; null = samostatný zápis. */
export function recordKey(c: Pick<Citation, "share" | "share_with"> | null | undefined): string | null {
  if (c?.share_with != null) return `w${c.share_with}`;
  if (c?.share != null) return `s${c.share}`;
  return null;
}

/** Stejný obsah: pramen, strana, odkaz, text a fotky s rámečky. */
export function sameContent(a: Citation, b: Citation): boolean {
  const content = (c: Citation) =>
    JSON.stringify([
      c.source,
      c.page.trim(),
      c.url.trim(),
      c.note.trim(),
      c.images ?? [],
      [...(c.frames ?? [])]
        .sort((x, y) => x.media - y.media)
        .map((f) => [f.media, f.left, f.top, f.width, f.height]),
    ]);
  return content(a) === content(b);
}

export interface DraftSave {
  /** Seznamy citací údajů formuláře. */
  lists: Citation[][];
  /** Údaj, u kterého se okno otevřelo, a pořadí zápisu v něm (null = nový zápis). */
  here: number;
  index: number | null;
  /** Obsah zápisu z okna. */
  saved: Citation;
  /** U kterých údajů formuláře zápis má být. */
  checked: boolean[];
  /** U kolika údajů mimo formulář zápis je (jen pro popis řádku). */
  elsewhere?: number;
  /** Zápis se osamostatnil: u ostatních údajů zůstane, jak byl. */
  detached?: boolean;
  /** Zápis vybraný z rodokmenu, jak vypadal před úpravou v okně. */
  picked?: Citation | null;
  /** Údaj formuláře, který je hlavní událostí zápisu; null = mimo formulář, undefined = beze změny. */
  main?: number | null;
}

/** Nové seznamy citací po uložení okna zápisu. */
export function applyRecord({ lists, here, index, saved, checked, elsewhere = 0, detached = false, picked = null, main }: DraftSave, share: () => number = newShare): Citation[][] {
  const original = index === null ? null : (lists[here]?.[index] ?? null);
  const oldKey = detached ? null : recordKey(original);
  // u kolika údajů formuláře osamostatněný zápis přestane být sdílený
  const sharedKey = detached ? recordKey(original) : null;
  const left = sharedKey ? lists.filter((l, i) => checked[i] && l.some((c) => recordKey(c) === sharedKey)).length : 0;
  const count = checked.filter(Boolean).length;
  const content: Citation = { ...saved };
  if (content.share_with == null && content.share == null && (count > 1 || content.link?.length)) content.share = share();
  const key = recordKey(content);
  // údaje jiných osob připojí jen jedna z citací
  let linked = false;
  return lists.map((list, i) => {
    let at = i === here && index !== null && list[index] ? index : -1;
    if (at < 0 && oldKey) at = list.findIndex((c) => recordKey(c) === oldKey);
    if (at < 0 && key) at = list.findIndex((c) => recordKey(c) === key);
    // vybraný zápis, který u údaje už je, se nezdvojí
    if (at < 0 && picked) at = list.findIndex((c) => sameContent(c, picked));
    // u ostatních údajů osamostatněný zápis zůstane, jen je uveden o něco méně krát
    if (!checked[i] && detached) return left ? list.map((c) => (recordKey(c) === sharedKey ? { ...c, shared: Math.max(0, (c.shared ?? 0) - left) } : c)) : list;
    if (!checked[i]) return at < 0 ? list : list.filter((_, k) => k !== at);
    // stejný samostatný zápis (zadaný dřív dvakrát) se převezme, nezdvojí
    if (at < 0) at = list.findIndex((c) => recordKey(c) === null && (sameContent(c, content) || (!!original && sameContent(c, original))));
    const next: Citation = { ...content, id: at < 0 ? null : (list[at].id ?? null), shared: count - 1 + elsewhere };
    next.main = main === undefined ? (list[at]?.main ?? false) : main === i;
    if (linked) {
      delete next.link;
      delete next.unlink;
      delete next.main_at;
    }
    linked = true;
    return at < 0 ? [...list, next] : list.map((c, k) => (k === at ? next : c));
  });
}
