// Stránky programu na webu. Web i nápověda jsou česky, slovensky (/sk/) a polsky (/pl/), ostatní jazyky dostanou češtinu.
import { language } from "$lib/i18n";

const WEB = "https://atavia.nethar.cz/";
const TRANSLATED = ["sk", "pl"];

/** Adresa stránky webu v jazyce programu, třeba `webPage("stazeni.html#prenosna")`. */
export function webPage(path = ""): string {
  return WEB + (TRANSLATED.includes(language()) ? `${language()}/` : "") + path;
}
