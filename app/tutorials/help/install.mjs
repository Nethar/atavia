#!/usr/bin/env node
// Kreslené obrázky postupu instalace v dalších jazycích: české SVG ze site/img/napoveda s přeloženými nápisy.
//   node app/tutorials/help/install.mjs
// Nápisy oken Windows a macOS jsou podle jejich jazykových verzí. Číslo za českým nápisem je místo na šířku,
// delší text se zmenší.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";

const IMG = new URL("../../../site/img/", import.meta.url);
const FILES = ["stazeny-soubor", "windows-varovani-1", "windows-varovani-2", "windows-inteligentni-rizeni", "prvni-spusteni", "mac-pretazeni", "mac-presto-otevrit"];
const LANGS = ["en", "de", "pl", "sk"];
// [česky, místo na šířku, anglicky, německy, polsky, slovensky]
const TEXTS = [
  ["Stažený soubor v prohlížeči", 0, "Downloaded file in the browser", "Heruntergeladene Datei im Browser", "Pobrany plik w przeglądarce", "Stiahnutý súbor v prehliadači"],
  ["Stažené soubory", 320, "Downloads", "Downloads", "Pobrane pliki", "Stiahnuté súbory"],
  ["Modré okno Windows, odkaz Další informace", 0, "Blue Windows window, More info link", "Blaues Windows-Fenster, Link Weitere Informationen", "Niebieskie okno Windows, łącze Więcej informacji", "Modré okno Windows, odkaz Ďalšie informácie"],
  ["Modré okno Windows, tlačítko Přesto spustit", 0, "Blue Windows window, Run anyway button", "Blaues Windows-Fenster, Schaltfläche Trotzdem ausführen", "Niebieskie okno Windows, przycisk Uruchom mimo to", "Modré okno Windows, tlačidlo Napriek tomu spustiť"],
  ["Systém Windows ochránil váš počítač", 415, "Windows protected your PC", "Der Computer wurde durch Windows geschützt", "System Windows ochronił ten komputer", "Systém Windows ochránil váš počítač"],
  ["Microsoft Defender SmartScreen zabránil spuštění", 415, "Microsoft Defender SmartScreen prevented an", "Von Microsoft Defender SmartScreen wurde der", "Filtr Microsoft Defender SmartScreen uniemożliwił", "Microsoft Defender SmartScreen zabránil spusteniu"],
  ["nerozpoznané aplikace.", 415, "unrecognized app from starting.", "Start einer unbekannten App verhindert.", "uruchomienie nierozpoznanej aplikacji.", "nerozpoznanej aplikácie."],
  ["Další informace", 200, "More info", "Weitere Informationen", "Więcej informacji", "Ďalšie informácie"],
  ["Nespouštět", 108, "Don’t run", "Nicht ausführen", "Nie uruchamiaj", "Nespúšťať"],
  ["Přesto spustit", 122, "Run anyway", "Trotzdem ausführen", "Uruchom mimo to", "Napriek tomu spustiť"],
  ["Aplikace:", 80, "App:", "App:", "Aplikacja:", "Aplikácia:"],
  ["Vydavatel:", 84, "Publisher:", "Herausgeber:", "Wydawca:", "Vydavateľ:"],
  ["Neznámý vydavatel", 300, "Unknown publisher", "Unbekannter Herausgeber", "Nieznany wydawca", "Neznámy vydavateľ"],
  ["První okno programu", 0, "The program’s first window", "Das erste Fenster des Programms", "Pierwsze okno programu", "Prvé okno programu"],
  ["Otevřít rodokmen…", 156, "Open a family tree…", "Stammbaum öffnen…", "Otwórz drzewo…", "Otvoriť rodokmeň…"],
  ["Nový rodokmen", 130, "New family tree", "Neuer Stammbaum", "Nowe drzewo", "Nový rodokmeň"],
  ["Přetažení programu do složky Aplikace", 0, "Dragging the program to the Applications folder", "Programm in den Ordner Programme ziehen", "Przeciągnięcie programu do folderu Aplikacje", "Presunutie programu do priečinka Aplikácie"],
  ["Aplikace", 120, "Applications", "Programme", "Aplikacje", "Aplikácie"],
  ["Nastavení systému, tlačítko Přesto otevřít", 0, "System Settings, Open Anyway button", "Systemeinstellungen, Schaltfläche Dennoch öffnen", "Ustawienia systemowe, przycisk Otwórz mimo to", "Systémové nastavenia, tlačidlo Otvoriť aj tak"],
  ["Soukromí a zabezpečení", 370, "Privacy &amp; Security", "Datenschutz &amp; Sicherheit", "Prywatność i ochrona", "Súkromie a bezpečnosť"],
  ["Přesto otevřít", 130, "Open Anyway", "Dennoch öffnen", "Otwórz mimo to", "Otvoriť aj tak"],
  ["Okno Windows 11: Inteligentní řízení aplikací zablokovalo aplikaci", 0, "Windows 11 window: Smart App Control blocked an app", "Windows-11-Fenster: Smart App Control hat eine App blockiert", "Okno Windows 11: Inteligentna kontrola aplikacji zablokowała aplikację", "Okno Windows 11: Inteligentné riadenie aplikácií zablokovalo aplikáciu"],
  ["Inteligentní řízení aplikací", 322, "Smart App Control", "Smart App Control hat eine", "Inteligentna kontrola aplikacji", "Inteligentné riadenie aplikácií"],
  ["zablokovalo aplikaci, která může", 322, "blocked an app that may be", "App blockiert, die möglicherweise", "zablokowała aplikację, która może", "zablokovalo aplikáciu, ktorá môže"],
  ["být nebezpečná", 322, "unsafe", "unsicher ist", "być niebezpieczna", "byť nebezpečná"],
  ["Získat aplikace ze Storu", 188, "Get apps from Store", "Apps aus dem Store abrufen", "Pobierz aplikacje ze Sklepu", "Získať aplikácie zo Storu"],
];
// nápisy, které jsou všude stejné
const SAME = /^(Atavia 2|Atavia\.2_…_x64-.*|setup\.exe|A|OK)$/;
// odhad šířky písma: úzká písmena zvlášť
const width = (text, size, bold) => [...text.replace("&amp;", "&")].reduce((w, c) => w + (/[ iljtfrI.,:’…]/.test(c) ? 0.32 : /[mwMW&]/.test(c) ? 0.86 : /[A-ZŠČÚĎ]/.test(c) ? 0.66 : 0.55), 0) * size * (bold ? 1.05 : 1);

LANGS.forEach((lang, n) => {
  const by = new Map(TEXTS.map(([cs, room, ...own]) => [cs, [own[n], room]]));
  const translate = (cs) => {
    if (SAME.test(cs)) return [cs, 0];
    if (!by.has(cs)) throw new Error(`Chybí překlad nápisu „${cs}“ (${lang})`);
    return by.get(cs);
  };
  mkdirSync(new URL(`${lang}/napoveda/`, IMG), { recursive: true });
  for (const name of FILES) {
    let svg = readFileSync(new URL(`napoveda/${name}.svg`, IMG), "utf8")
      .replace(/<title>(.*?)<\/title>/, (m, cs) => `<title>${translate(cs)[0]}</title>`)
      .replace(/(<text [^>]*font-size=")([\d.]+)("[^>]*>(?:<tspan[^>]*>)?)([^<]+)/g, (m, a, size, z, cs) => {
        const [text, room] = translate(cs);
        const need = width(text, +size, /font-weight="[67]00"/.test(z));
        return `${a}${room && need > room ? Math.floor((size * room * 2) / need) / 2 : size}${z}${text}`;
      });
    if (name === "windows-varovani-1") {
      // rámeček a ukazatel podle délky odkazu
      const wide = Math.round(width(translate("Další informace")[0], 18)) + 22;
      svg = svg.replace('x="30" y="142" width="146"', `x="30" y="142" width="${wide}"`).replace("translate(150 162)", `translate(${wide + 4} 162)`);
    }
    if (name === "windows-inteligentni-rizeni") {
      // tři řádky jednoho nadpisu mají stejné písmo
      const title = /(<text x="88"[^>]*font-size=")([\d.]+)/g;
      const least = Math.min(...[...svg.matchAll(title)].map((m) => +m[2]));
      svg = svg.replace(title, `$1${least}`);
    }
    writeFileSync(new URL(`${lang}/napoveda/${name}.svg`, IMG), svg);
  }
});
