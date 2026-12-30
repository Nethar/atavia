// Seznam změn na webu (site/zmeny.html).
// PR s novinkou pro uživatele přidá vlastní soubor changes/<číslo PR>.txt (každý neprázdný
// řádek = jedna věta pro uživatele), takže se PR v seznamu změn nepotkávají. Starší způsob,
// řádek <li>…</li> ve skrytém oddílu „Připravuje se“ (id="dalsi"), dál funguje.
// Po vydání verze job finish v nightly.yml přesune řádky, které byly v sestaveném stavu main,
// Řádek může začínat „Nová funkce: “, „Vylepšení: “ nebo „Oprava: “ (bez předpony je to vylepšení);
// web (site/zmeny.js) podle toho řadí změny verze do skupin.
// pod číslo této verze a soubory changes/ z tohoto stavu smaže. Verze, jejíž sestavení se
// nedokončilo, tak v seznamu není a její řádky dostane další vydaná verze.
// Použití: node changelog.mjs release <verze> <sestavený stav> [kořen repozitáře]
//            sestavený stav = adresář se site/zmeny.html a changes/ ze sestaveného commitu
//          node changelog.mjs notes <sestavený stav>
//          node changelog.mjs guard <zmeny.html před> <zmeny.html po>
//            selže, když PR mění oddíly už vydaných verzí (hlídá pr-check.sh; opravy jen PR „Seznam změn: …“)
//            vypíše čekající řádky jako poznámky k vydání („- věta“), pro okno aktualizace
import { existsSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const MONTHS = ["ledna", "února", "března", "dubna", "května", "června", "července", "srpna", "září", "října", "listopadu", "prosince"];
const PENDING = /(<section class="changes" id="dalsi"[^>]*>[\s\S]*?<ul class="tips">)([\s\S]*?)(\s*<\/ul>\s*<\/section>)/;

/** Řádky <li> čekající na vydání. */
export function pendingItems(html) {
  const m = html.match(PENDING);
  if (!m) throw new Error("V zmeny.html chybí oddíl id=\"dalsi\"");
  return m[2].match(/<li>[\s\S]*?<\/li>/g) ?? [];
}

/** Druhy změn: řádek v changes/*.txt může začínat „Nová funkce: “, „Vylepšení: “ nebo „Oprava: “. */
const KATEGORIE = [
  [/^nov[áa] funkce\s*:\s*/i, "nova"],
  [/^vylep[šs]en[ií]\s*:\s*/i, "vylepseni"],
  [/^oprav(a|y|eno)( chyb[yy]?)?\s*:\s*/i, "oprava"],
];

/** Rozdělí řádek na druh a text; bez předpony je to vylepšení. */
export function kategorie(line) {
  for (const [re, kat] of KATEGORIE) if (re.test(line)) return [kat, line.replace(re, "")];
  return ["vylepseni", line];
}

const escape = (t) => t.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

/** Soubory changes/*.txt (seřazené podle čísla PR) a jejich řádky jako <li>. */
export function changeFiles(dir) {
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .filter((name) => name.endsWith(".txt"))
    .sort((a, b) => a.localeCompare(b, "en", { numeric: true }))
    .map((name) => ({
      name,
      items: readFileSync(join(dir, name), "utf8")
        .split(/\r?\n/)
        .map((line) => line.trim())
        .filter(Boolean)
        .map((line) => {
          const [kat, text] = kategorie(line);
          return `<li class="${kat}">${escape(text)}</li>`;
        }),
    }));
}

/** Poznámky k vydání z řádků <li>: text bez značek, každý řádek „- věta“. */
export function notes(items) {
  const decode = (t) =>
    t.replace(/&nbsp;/g, " ").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, '"').replace(/&amp;/g, "&");
  return items
    .map((li) => decode(li.replace(/<[^>]*>/g, "")).replace(/\s+/g, " ").trim())
    .filter(Boolean)
    .map((t) => `- ${t}`);
}

/** „18. prosince 2026“ podle času v Praze. */
export function czechDate(date) {
  const [y, mo, d] = new Intl.DateTimeFormat("en-CA", { timeZone: "Europe/Prague" }).format(date).split("-").map(Number);
  return `${d}. ${MONTHS[mo - 1]} ${y}`;
}

/** Text řádku <li> bez značek a tříd, pro porovnání. */
const plain = (li) => li.replace(/<[^>]*>/g, "").replace(/\s+/g, " ").trim();

/**
 * Přesune řádky `items` z oddílu „Připravuje se“ pod novou verzi (nad dosavadní nejnovější)
 * a přidá k nim řádky `extra` ze souborů changes/. Řádky přidané do main až po sestavení
 * zůstanou čekat. Bez řádků vrátí html beze změny.
 */
export function release(html, version, items, date, extra = []) {
  const m = html.match(PENDING);
  if (!m) throw new Error("V zmeny.html chybí oddíl id=\"dalsi\"");
  if (html.includes(`id="v${version}"`)) return html;
  let rest = m[2];
  const moved = [];
  for (const item of items) {
    if (!rest.includes(item)) continue;
    rest = rest.replace(item, "");
    moved.push(item);
  }
  // Řádek, který už je pod některou vydanou verzí, se nevydá podruhé: sestavení dvou verzí za
  // sebou může vidět tentýž soubor changes/ (smaže ho až dokončení té první).
  const done = new Set((released(html).match(/<li[^>]*>[\s\S]*?<\/li>/g) ?? []).map(plain));
  moved.push(...extra);
  for (let i = moved.length - 1; i >= 0; i--) if (done.has(plain(moved[i]))) moved.splice(i, 1);
  if (!moved.length) return html;
  rest = rest.replace(/\n\s*\n/g, "\n").replace(/\s+$/, "");
  const section = [
    "",
    "",
    `    <section class="changes" id="v${version}">`,
    `      <h2>${version} <span class="date">${czechDate(date)}</span></h2>`,
    `      <ul class="tips">`,
    ...moved.map((li) => `        ${li}`),
    `      </ul>`,
    `    </section>`,
  ].join("\n");
  const start = m.index;
  const end = start + m[0].length;
  return html.slice(0, start) + m[1] + rest + m[3] + section + html.slice(end);
}

/** Oddíly vydaných verzí: vše za oddílem „Připravuje se“ (bez rozdílů v bílých znacích). */
export function released(html) {
  const m = html.match(PENDING);
  if (!m) throw new Error("V zmeny.html chybí oddíl id=\"dalsi\"");
  return html.slice(m.index + m[0].length).replace(/\s+/g, " ").trim();
}

/** Čekající řádky sestaveného stavu: z oddílu „Připravuje se“ a ze souborů changes/. */
function built(dir) {
  const files = changeFiles(join(dir, "changes"));
  return {
    pending: pendingItems(readFileSync(join(dir, "site/zmeny.html"), "utf8")),
    files,
    extra: files.flatMap((f) => f.items),
  };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [cmd, ...args] = process.argv.slice(2);
  if (cmd === "notes" && args[0]) {
    const b = built(args[0]);
    const lines = notes([...b.pending, ...b.extra]);
    console.log(lines.length ? lines.join("\n") : "- drobné opravy a vylepšení");
    process.exit(0);
  }
  if (cmd === "guard" && args[1]) {
    const [before, after] = args.map((f) => released(readFileSync(f, "utf8")));
    if (before !== after) {
      console.error(
        "PR mění oddíly už vydaných verzí v site/zmeny.html. Novinky patří do changes/<číslo PR>.txt " +
          "(viz changes/README.md). Opravu vydaného seznamu změn pojmenujte „Seznam změn: …“.",
      );
      process.exit(1);
    }
    console.log("Vydané verze v seznamu změn beze změny.");
    process.exit(0);
  }
  const [version, dir, root = fileURLToPath(new URL("../../", import.meta.url))] = args;
  if (cmd !== "release" || !version || !dir) {
    console.error("Použití: node changelog.mjs release <verze> <sestavený stav> [kořen repozitáře]");
    console.error("         node changelog.mjs notes <sestavený stav>");
    process.exit(1);
  }
  const file = join(root, "site/zmeny.html");
  const html = readFileSync(file, "utf8");
  const b = built(dir);
  const next = release(html, version, b.pending, new Date(), b.extra);
  if (next === html) console.log(`Seznam změn: pro ${version} nic nového.`);
  else {
    writeFileSync(file, next);
    console.log(`Seznam změn: přidána verze ${version}.`);
  }
  // soubory, které už jsou ve vydané verzi (i ty bez řádků); novější zůstanou čekat
  for (const f of b.files) rmSync(join(root, "changes", f.name), { force: true });
}
