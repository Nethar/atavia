// Stránky programu na webu. Web i nápověda jsou česky, slovensky (/sk/), polsky (/pl/), německy (/de/) a anglicky (/en/), ostatní jazyky dostanou angličtinu.
import { language } from "$lib/i18n";

const WEB = "https://atavia.nethar.cz/";
const TRANSLATED = ["cs", "sk", "pl", "de", "en"];

/** Adresa stránky webu v jazyce programu, třeba `webPage("stazeni.html#prenosna")`. */
export function webPage(path = ""): string {
  const lang = TRANSLATED.includes(language()) ? language() : "en";
  return WEB + (lang === "cs" ? "" : `${lang}/`) + path;
}
