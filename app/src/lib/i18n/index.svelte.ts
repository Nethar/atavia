// Překlady rozhraní. Zdrojem je čeština (cs.ts); ostatní jazyky jsou stejně stavěné
// objekty, ve kterých smí něco chybět – chybějící texty se vezmou z češtiny.
//
// Použití v komponentě:  import { t } from "$lib/i18n";  …  {t().common.close}
// t() čte reaktivní stav, takže se po změně jazyka texty samy přepíšou.
import { cs } from "./cs";

/** Texty jednoho jazyka (podoba podle češtiny, řetězce i funkce s parametry). */
export type Messages = Widen<typeof cs>;
type Widen<T> = T extends string
  ? string
  : T extends (...args: infer A) => string
    ? (...args: A) => string
    : { [K in keyof T]: Widen<T[K]> };

/** Překlad, ve kterém mohou texty chybět. */
export type Translation = DeepPartial<Messages>;
type DeepPartial<T> = T extends string | ((...args: never[]) => string) ? T : { [K in keyof T]?: DeepPartial<T[K]> };

export type Lang = "cs" | "sk" | "en" | "de" | "pl" | "fr" | "pt";

/** Jazyky v nabídce, každý svým vlastním názvem. */
export const LANGUAGES: { code: Lang; name: string }[] = [
  { code: "cs", name: "Čeština" },
  { code: "sk", name: "Slovenčina" },
  { code: "en", name: "English" },
  { code: "de", name: "Deutsch" },
  { code: "pl", name: "Polski" },
  { code: "fr", name: "Français" },
  { code: "pt", name: "Português" },
];

const loaders: Record<Exclude<Lang, "cs">, () => Promise<{ default: Translation }>> = {
  sk: () => import("./sk"),
  en: () => import("./en"),
  de: () => import("./de"),
  pl: () => import("./pl"),
  fr: () => import("./fr"),
  pt: () => import("./pt"),
};

const STORAGE_KEY = "language";

const state = $state({ lang: "cs" as Lang, messages: cs as Messages });

/** Texty v aktuálním jazyce. */
export function t(): Messages {
  return state.messages;
}

const LOCALES: Record<Lang, string> = { cs: "cs-CZ", sk: "sk-SK", en: "en-GB", de: "de-DE", pl: "pl-PL", fr: "fr-FR", pt: "pt-PT" };

/** Národní prostředí pro formátování dat a čísel (toLocaleString …). */
export function locale(): string {
  return LOCALES[state.lang];
}

/** Aktuální jazyk. */
export function language(): Lang {
  return state.lang;
}

function merge<T>(base: T, over: DeepPartial<T> | undefined): T {
  if (over === undefined) return base;
  // pole (názvy měsíců …) se přebírá celé a zůstane polem, jinak by ho {#each} neprošel
  if (typeof base !== "object" || base === null || Array.isArray(base)) return over as T;
  const out: Record<string, unknown> = { ...(base as Record<string, unknown>) };
  for (const [k, v] of Object.entries(over as Record<string, unknown>)) {
    out[k] = merge((base as Record<string, unknown>)[k], v as never);
  }
  return out as T;
}

/** Přepne jazyk rozhraní; s `remember` si ho zapamatuje i pro další spuštění. */
export async function setLanguage(lang: Lang, remember = true): Promise<void> {
  const messages = lang === "cs" ? (cs as Messages) : merge<Messages>(cs as Messages, (await loaders[lang]()).default);
  state.lang = lang;
  state.messages = messages;
  tellCore(lang);
  if (remember) rememberLanguage(lang);
  if (typeof document !== "undefined") document.documentElement.lang = lang;
}

/** Jazyk i pro texty z jádra (hlášky, historie změn, PDF, export). */
function tellCore(lang: Lang) {
  if (typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) return;
  import("@tauri-apps/api/core")
    .then(({ invoke }) => invoke("set_language", { lang }))
    .catch(() => {});
}

function rememberLanguage(lang: Lang) {
  try {
    localStorage.setItem(STORAGE_KEY, lang);
  } catch {
    // bez úložiště jen pro toto spuštění
  }
}

/** Jazyk uložený v nastavení nebo při prvním spuštění. */
export function savedLanguage(): Lang | null {
  let saved: string | null = null;
  try {
    saved = localStorage.getItem(STORAGE_KEY);
  } catch {
    saved = null;
  }
  const code = saved?.slice(0, 2).toLowerCase();
  return LANGUAGES.find((l) => l.code === code)?.code ?? null;
}

/** Uložený jazyk, jinak čeština. Při prvním spuštění se jazyk počítače předvolí v uvítání (features/welcome). */
export function preferredLanguage(): Lang {
  return savedLanguage() ?? "cs";
}

/**
 * Texty jedné funkce (okna, bloku) mimo společný cs.ts, aby si souběžně vyvíjené
 * funkce nepřepisovaly stejný soubor. Použití ve features/<funkce>/texts.ts:
 *
 *   export const tx = localized({
 *     cs: { title: "Hledat", found: (n: number) => `Nalezeno: ${n}` },
 *     sk: { title: "Hľadať" },
 *     en: { title: "Search", found: (n) => `Found: ${n}` },
 *   });
 *
 * a v komponentě {tx().title}. Chybějící texty se vezmou z češtiny.
 */
export function localized<T extends object>(
  texts: { cs: T } & Partial<Record<Exclude<Lang, "cs">, DeepPartial<Widen<T>>>>,
): () => Widen<T> {
  const cache = new Map<Lang, Widen<T>>();
  const get = () => {
    const lang = state.lang;
    let m = cache.get(lang);
    if (!m) {
      const base = texts.cs as unknown as Widen<T>;
      m = lang === "cs" ? base : merge<Widen<T>>(base, texts[lang] as DeepPartial<Widen<T>> | undefined);
      cache.set(lang, m);
    }
    return m;
  };
  sources.push(() => [texts.cs, get()]);
  return get;
}

/** Zdroje textů (společné a funkcí): dvojice čeština – aktuální jazyk. */
const sources: (() => [object, object])[] = [() => [cs, state.messages]];

/**
 * Převede text rozhraní v aktuálním jazyce zpět na český zdroj (např. titulek okna
 * pro výběr kapitoly nápovědy, která počítá s českými názvy). Najde nejdelší přeložený
 * text, kterým `text` začíná, a nahradí ho českým; zbytek ponechá. Texty s parametry
 * (funkce) se nepřevádějí.
 */
export function toCzech(text: string): string {
  if (state.lang === "cs") return text;
  let best: [string, string] | null = null;
  const walk = (base: unknown, cur: unknown) => {
    if (typeof cur === "string" && typeof base === "string") {
      if (cur.length >= 3 && text.startsWith(cur) && (!best || cur.length > best[0].length)) best = [cur, base];
      return;
    }
    if (base && cur && typeof base === "object" && typeof cur === "object") {
      for (const [k, v] of Object.entries(cur as Record<string, unknown>)) walk((base as Record<string, unknown>)[k], v);
    }
  };
  for (const pair of sources) walk(...pair());
  const found = best as [string, string] | null;
  return found ? found[1] + text.slice(found[0].length) : text;
}

export { pluralCs, pluralPl } from "./plural";
