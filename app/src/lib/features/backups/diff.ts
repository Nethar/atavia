// V čem se záloha liší od dnešního rodokmenu (okno Zálohy rodokmenu).
import { tx } from "./texts";

/** Kolik záznamů je v záloze méně (`missing`) a kolik více (`extra`) než dnes. */
export interface Count {
  missing: number;
  extra: number;
}

/** Odpověď příkazu `backup_diff`. */
export interface BackupDiff {
  people: Count;
  /** Osoby v obou stavech, které mají jiné údaje. */
  changed: number;
  media: Count;
  sources: Count;
  /** Liší se i něco dalšího (místo, popis fotky, pramen, skupina, uložený strom). */
  other: boolean;
}

/** Rozdíl jednou větou: „o 12 osob méně, 3 osoby upravené“. */
export function diffText(d: BackupDiff): string {
  const x = tx();
  const parts = [
    d.people.missing && x.fewerPeople(d.people.missing),
    d.people.extra && x.morePeople(d.people.extra),
    d.changed && x.changedPeople(d.changed),
    d.media.missing && x.fewerMedia(d.media.missing),
    d.media.extra && x.moreMedia(d.media.extra),
    d.sources.missing && x.fewerSources(d.sources.missing),
    d.sources.extra && x.moreSources(d.sources.extra),
  ].filter((p) => typeof p === "string");
  if (parts.length === 0) return d.other ? x.onlySmall : x.same;
  if (d.other) parts.push(x.alsoSmall);
  return parts.join(", ");
}

/** Proč zálohu nejde porovnat. */
export function diffError(e: unknown): string {
  const code = (e as { code?: string })?.code;
  return code === "password_required" || code === "wrong_password" ? tx().otherPassword : tx().unreadable;
}
