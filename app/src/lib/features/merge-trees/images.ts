// Snímky, které má soubor GEDCOM odebrat od zápisu nebo vyměnit: typy a co výběr způsobí.

/** Kde se snímek používá; `record` = zápis z pramene, `null` = fotka nebo portrét osoby. */
export interface ImageUse {
  person: number | null;
  name: string;
  what: string;
  book: string;
  page: string;
  record: number | null;
}

export interface ImageChange {
  key: string;
  action: "remove" | "replace";
  media: number;
  title: string;
  size: number;
  /** Jen odkaz na soubor na disku. */
  linked: boolean;
  uses: ImageUse[];
  elsewhere: ImageUse[];
  /** Nový obrázek ze souboru GEDCOM. */
  new_media: number | null;
  new_size: number;
  /** Kolik zápisů přijde o rámeček. */
  frames_lost: number;
}

export interface ImagePlan {
  changes: ImageChange[];
  skipped: string[];
}

export interface ImageReport {
  removed: number;
  deleted: number;
  replaced: number;
  left: number;
}

/** Zaškrtnuté změny podle klíče. */
type Picked = Record<string, unknown>;

/** Kde snímek po odebrání zůstane, provedou-li se i ostatní zaškrtnutá odebrání téhož snímku. */
export function staysAt(c: ImageChange, all: ImageChange[], picked: Picked): ImageUse[] {
  const gone = new Set(
    all.filter((o) => o.action === "remove" && o.media === c.media && picked[o.key] === true).map((o) => o.uses[0]?.record),
  );
  return c.elsewhere.filter((u) => u.record === null || !gone.has(u.record));
}

/** Kolik bajtů se zaškrtnutými změnami ušetří (kladné číslo, nebo 0). */
export function savedBytes(all: ImageChange[], picked: Picked): number {
  const deleted = new Set<number>();
  let bytes = 0;
  for (const c of all) {
    if (picked[c.key] !== true || c.linked) continue;
    if (c.action === "remove") {
      if (!deleted.has(c.media) && !staysAt(c, all, picked).length) {
        deleted.add(c.media);
        bytes += c.size;
      }
    }
  }
  for (const c of all) {
    if (picked[c.key] === true && c.action === "replace" && !c.linked && !deleted.has(c.media)) bytes += c.size - c.new_size;
  }
  return Math.max(0, bytes);
}
