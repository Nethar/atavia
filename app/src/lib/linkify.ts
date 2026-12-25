// Odkazy v textu poznámek: adresy https://…, www.… a zápis [text](adresa)
//. Zbytek zůstává obyčejný text.

export type TextPart = {
  text: string;
  url?: string;
  /** Kde část v původním textu začíná a končí. */
  start: number;
  end: number;
};

const LINK = /\[([^\]\n]+)\]\((https?:\/\/[^\s)]+)\)|\b((?:https?:\/\/|www\.)[^\s<>"']+)/gi;
/** Interpunkce na konci adresy patří spíš do věty („viz https://…/x.“). */
const TRAILING = /[.,;:!?)\]}'"»“]+$/;

export function linkify(text: string): TextPart[] {
  const parts: TextPart[] = [];
  let last = 0;
  for (const m of text.matchAll(LINK)) {
    const start = m.index ?? 0;
    let label: string;
    let url: string;
    let end: number;
    if (m[1] !== undefined) {
      label = m[1];
      url = m[2];
      end = start + m[0].length;
    } else {
      let raw = m[3];
      const trail = raw.match(TRAILING)?.[0] ?? "";
      // uzavírací závorka zůstane, když je v adrese i otevírací (Wikipedie)
      const keepParen = trail.startsWith(")") && raw.includes("(");
      if (trail && !keepParen) raw = raw.slice(0, -trail.length);
      label = raw;
      url = raw.toLowerCase().startsWith("www.") ? `https://${raw}` : raw;
      end = start + raw.length;
    }
    if (start > last) parts.push({ text: text.slice(last, start), start: last, end: start });
    parts.push({ text: label, url, start, end });
    last = end;
  }
  if (last < text.length) parts.push({ text: text.slice(last), start: last, end: text.length });
  return parts;
}

/** Odkazy v textu v pořadí, každá adresa jednou; adresa bez pojmenování se ukáže bez https://. */
export function linksIn(text: string): { label: string; url: string }[] {
  const links = new Map<string, string>();
  for (const { text: label, url } of linkify(text)) {
    if (url && !links.has(url)) links.set(url, label.replace(/^https?:\/\//i, ""));
  }
  return [...links].map(([url, label]) => ({ url, label }));
}

/** Adresa na daném místě textu (klepnutí s klávesou ⌘ nebo Ctrl v políčku). */
export function linkAt(text: string, at: number): string | undefined {
  return linkify(text).find((p) => p.url && p.start <= at && at <= p.end)?.url;
}
