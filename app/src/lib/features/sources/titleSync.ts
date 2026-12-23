// Název pramene složený z rozsahu (typ N/O/Z, období, obce) a náhradní název při uložení.
// Dokud ho uživatel nepřepíše, skládá ho formulář (`SourceForm`) po každé změně znovu.
import { SCOPE_KINDS, type SourceScope } from "./state.svelte";

export function yearsText(scope: SourceScope): string {
  const { from, to } = scope;
  if (from != null && to != null) return from === to ? `${from}` : `${from}–${to}`;
  return `${from ?? to ?? ""}`;
}

export function kindLetters(scope: SourceScope, short: Record<string, string>): string {
  return SCOPE_KINDS.filter((k) => scope.kinds.includes(k)).map((k) => short[k]).join("");
}

/** Svazek slovy („svazek XIX“); co uživatel napsal i se slovem („kniha 3“), zůstane. */
function volumeText(scope: SourceScope, volumeOf: (v: string) => string): string {
  const v = scope.volume.trim();
  return !v || /\s/.test(v) ? v : volumeOf(v);
}

/** Nový název z rozsahu, např. „Matrika N Zhoř 1843–1892, svazek XIX“. */
export function composeTitle(scope: SourceScope, short: Record<string, string>, register: string, volumeOf: (v: string) => string): string {
  const letters = kindLetters(scope, short);
  const book = [letters ? register : "", letters, scope.places.join(", "), yearsText(scope)].filter(Boolean).join(" ");
  return [book, volumeText(scope, volumeOf)].filter(Boolean).join(", ");
}

/** Název pro pramen, kterému uživatel název nevyplnil: z rozsahu, signatury nebo jiného údaje. */
export function fallbackTitle(
  data: { title: string; author: string; repository: string; call_number: string; url: string; note: string; scope: SourceScope },
  short: Record<string, string>,
  register: string,
  volumeOf: (v: string) => string,
  sign: (s: string) => string,
  untitled: string,
): string {
  if (data.title.trim()) return data.title.trim();
  const fromScope = composeTitle(data.scope, short, register, volumeOf);
  if (fromScope) return fromScope;
  const call = data.call_number.trim();
  if (call) return [data.repository.trim(), sign(call)].filter(Boolean).join(", ");
  const other = [data.author, data.repository, data.note.split("\n")[0], data.url].map((x) => x.trim()).find(Boolean);
  return other || untitled;
}

/** Je ve formuláři pramene vůbec něco vyplněné? */
export function anythingFilled(data: {
  title: string;
  author: string;
  repository: string;
  call_number: string;
  url: string;
  note: string;
  scope: SourceScope;
}): boolean {
  const s = data.scope;
  return (
    [data.title, data.author, data.repository, data.call_number, data.url, data.note].some((x) => x.trim()) ||
    s.kinds.length > 0 ||
    s.from != null ||
    s.to != null ||
    s.places.length > 0 ||
    !!s.volume.trim()
  );
}
