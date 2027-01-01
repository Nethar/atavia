// Smyšlené rodokmeny pro snímky nápovědy. Jeden řádek = jeden záznam GEDCOM, části odděluje „|“:
//   I1 Jméno /Příjmení/Rodné příjmení/ | BIRT = datum, místo ^S1 strana : opis zápisu | OCCU povolání = datum, místo | FAMC F1
// Fotka osoby je „PHOTO soubor.jpg rok Název // komentář“, portrét „PHOTO portrét:soubor.jpg Název“, listina „PHOTO listina:…“.
// Poznámka je „NOTE text“ (¶ = nový řádek), vlastní údaj „FACT název~hodnota“.
// Fotky zápisu jsou za ním: „ #soubor.jpg Název #jiný.jpg Název [vlevo nahoře šířka výška]“ (rámeček v bodech fotky).
import { data, names } from "../lang.mjs";

const DVORAKOVI = `
I1 Jindřich /Dvořák/ | SEX M | BIRT = 12 MAR 1885, Telč | BAPM = 15 MAR 1885, Telč | OCCU kovář = FROM 1905 TO 1950, Telč | DEAT = 4 NOV 1950, Telč ^S3 fol. 143 | BURI = 8 NOV 1950, Telč | FAMC F1 | FAMS F4
I2 Marie /Dvořáková/Šimková/ | SEX F | BIRT = 2 FEB 1889, Třebíč ^S4 fol. 201 : Marie, manželská dcera Jana Šimka, krejčího v Třebíči | DEAT = 1962, Telč | FAMC F3 | FAMS F4
I3 Josef /Dvořák/ | SEX M | BIRT = 1852, Telč ^S1 fol. 41 : Josef, manželský syn Františka Dvořáka, rolníka v Telči č. 17 | RESI = 1880, Telc | OCCU rolník | DEAT = 1921, Telč ^S3 fol. 77 | FAMC F2 | FAMS F1
I4 Anna /Dvořáková/Benešová/ | SEX F | BIRT = ABT 1856, Mrákotín | DEAT = 1930, Telč | FAMS F1 | FAMC F32
I5 František /Dvořák/ | SEX M | BIRT = 1820, Telč | DEAT = 1880, Telč | FAMS F2 | FAMC F30
I6 Kateřina /Dvořáková/Novotná/ | SEX F | BIRT = 1825 | DEAT = 1890 | FAMS F2
I7 Jan /Šimek/ | SEX M | BIRT = 1860, Třebíč ^S4 fol. 88 : Jan, manželský syn Martina Šimka, krejčího v Zámostí č. 5 | DEAT = 1925, Třebíč | FAMS F3 | FAMC F33
I8 Božena /Šimková/Kubátová/ | SEX F | BIRT = 1863 ^S5 fol. 12 | DEAT = 1940, Třebíč | FAMS F3
I9 Jaroslav /Dvořák/ | SEX M | BIRT = 7 MAY 1910, Telč | OCCU učitel | DEAT = 1985, Jihlava | FAMC F4 | FAMS F5
I10 Ludmila /Dvořáková/ | SEX F | BIRT = 1913, Telč | DEAT = 2001, Brno | FAMC F4
I11 Karel /Dvořák/ | SEX M | BIRT = 1919, Telč | DEAT = 1944 | FAMC F4
I12 Věra /Dvořáková/Horáková/ | SEX F | BIRT = 1914, Jihlava | DEAT = 1999, Jihlava | FAMS F5 | FAMC F20
I13 Petr /Dvořák/ | SEX M | BIRT = 14 DEC 1940, Jihlava | DEAT = 2012, Jihlava | FAMC F5
I14 Jana /Dvořáková/ | SEX F | BIRT = 1943, Jihlava | DEAT = 3 DEC 2020 | FAMC F5
I15 Josef /Dvořák/ | SEX M | BIRT = 1887, Telč | DEAT = 1915 | FAMC F1
I16 Božena /Šimková/Dvořáková/ | SEX F | BIRT = 1890, Telč | DEAT = 1968 | FAMC F1
F1 HUSB I3 | WIFE I4 | MARR = 1883, Telč | CHIL I1 | CHIL I15 | CHIL I16
F2 HUSB I5 | WIFE I6 | CHIL I3 | MARR Y
F3 HUSB I7 | WIFE I8 | CHIL I2 | MARR Y
F4 HUSB I1 | WIFE I2 | MARR = 14 JUN 1908, Telč | CHIL I9 | CHIL I10 | CHIL I11
F5 HUSB I9 | WIFE I12 | MARR = 27 DEC 1937, Jihlava | CHIL I13 | CHIL I14
`;
const DEEPER = `
I20 Antonín /Horák/ | SEX M | BIRT = 3 MAR 1884, Jihlava | DEAT = 1951, Jihlava | OCCU tkadlec | RESI = 1914, Jihlava č. 12 | RESI = 1925, Brněnská 14, Jihlava | FAMC F21 | FAMS F20
I21 Růžena /Horáková/Veselá/ | SEX F | BIRT = 1888, Polná | DEAT = 1960, Jihlava | FAMC F22 | FAMS F20
I22 Vojtěch /Horák/ | SEX M | BIRT = 1851, Jihlava | DEAT = 1919, Jihlava | OCCU tkadlec | RESI = 1884, Jihlava č.p. 12 | FAMC F23 | FAMS F21
I23 Barbora /Horáková/Malá/ | SEX F | BIRT = 1855, Kamenice | DEAT = 1927, Jihlava | FAMS F21
I24 Tomáš /Veselý/ | SEX M | BIRT = 1849, Polná | DEAT = 1911, Polná | OCCU řezník | RESI = 1888, Polná č. 31 | FAMS F22
I25 Františka /Veselá/Dušková/ | SEX F | BIRT = 1858, Polná | DEAT = 1934, Polná | FAMS F22
I26 Matěj /Horák/ | SEX M | BIRT = 1818, Jihlava | DEAT = 1877, Jihlava | OCCU tkadlec | FAMS F23
I27 Apolena /Horáková/Křížová/ | SEX F | BIRT = 1822, Rantířov | DEAT = 1890, Jihlava | FAMS F23
I30 Jakub /Dvořák/ | SEX M | BIRT = 1788, Telč č. 17 | DEAT = 1851, Telč | OCCU chalupník | RESI = 1820, Telč č. 17 | RESI = 1830, Telč č.p. 17 | FAMC F31 | FAMS F30
I31 Mariana /Dvořáková/Nováková/ | SEX F | BIRT = 1794, Mrákotín | DEAT = 1860, Telč | FAMS F30
I32 Josef /Dvořák/ | SEX M | BIRT = 1755, Telč | DEAT = 1809, Telč | FAMS F31
I33 Kateřina /Dvořáková/Svobodová/ | SEX F | BIRT = 1760, Telč | DEAT = 1822, Telč | FAMS F31
I34 Václav /Beneš/ | SEX M | BIRT = 1825, Mrákotín č. 8 | DEAT = 1890, Mrákotín | OCCU mlynář | RESI = 1856, Mrákotín č. 8 | FAMS F32
I35 Josefa /Benešová/Pokorná/ | SEX F | BIRT = 1830, Mrákotín | DEAT = 1899, Mrákotín | FAMS F32
I36 Martin /Šimek/ | SEX M | BIRT = 1826, Třebíč | DEAT = 1884, Třebíč | OCCU krejčí | RESI = 1860, Třebíč, Zámostí 5 | FAMS F33
I37 Terezie /Šimková/Doležalová/ | SEX F | BIRT = 1833, Třebíč | DEAT = 1901, Třebíč | FAMS F33
I40 Johann /Šimek/ | SEX M | BIRT = 1860, Třebíč | DEAT = 1925, Třebíč | OCCU krejčí
F20 HUSB I20 | WIFE I21 | MARR = 1909, Jihlava | CHIL I12
F21 HUSB I22 | WIFE I23 | MARR = 1876, Jihlava | CHIL I20
F22 HUSB I24 | WIFE I25 | MARR = 1880, Polná | CHIL I21
F23 HUSB I26 | WIFE I27 | CHIL I22 | MARR Y
F30 HUSB I30 | WIFE I31 | MARR = 1815, Telč | CHIL I5
F31 HUSB I32 | WIFE I33 | CHIL I30 | MARR Y
F32 HUSB I34 | WIFE I35 | CHIL I4 | MARR Y
F33 HUSB I36 | WIFE I37 | MARR = 1855, Třebíč | CHIL I7
S1 TITL Matrika N Telč 1843–1866 | REPO R1 14203
S2 TITL Matrika O Telč 1870–1910 | REPO R1 14230
S3 TITL Matrika Z Telč 1898–1950 | REPO R1 14251
S4 TITL Matrika N Třebíč 1855–1895 | REPO R1 15112
S5 TITL Matrika narozených Třebíč 1855-1895 | REPO R1 15112
S6 TITL Sčítání lidu 1910, Telč | REPO R1 okres Dačice
R1 MZA Brno
`;
const TREES = {
  // šestnáct osob bez pramenů
  Dvořákovi: DVORAKOVI.replaceAll(/ \^[^|\n]*(?= \||$)/gm, "").replace(" | FAMC F32", ""),
  Rodovi: `
I1 Jan /Rodový/ | SEX M | FAMS F0
I2 Marie /Rodová/ | SEX F | FAMS F0
I3 Petr /Rodový/ | SEX M | FAMC F0 | FAMS F1 | FAMS F2
I4 Eva /Rodová/ | SEX F | FAMC F0
I5 Anna /Rodová/ | SEX F | FAMS F1
I6 Klára /Rodová/ | SEX F | FAMS F2
I7 Tomáš /Rodový/ | SEX M | FAMC F1
I8 Emil /Rodový/ | SEX M | FAMC F2
F0 HUSB I1 | WIFE I2 | CHIL I3 | CHIL I4 | MARR = 1 MAY 1900
F1 HUSB I3 | WIFE I5 | CHIL I7 | MARR
F2 HUSB I3 | WIFE I6 | CHIL I8 | MARR
`,
  Svazky: `
I1 Josef /Marek/ | SEX M | BIRT = 1950 | FAMS F0 | FAMS F1 | FAMS F2
I2 Jana /Marková/ | SEX F | BIRT = 1952 | FAMS F0
I3 Eva /Benešová/ | SEX F | BIRT = 1956 | FAMS F1
I4 Hana /Marková/ | SEX F | BIRT = 1960 | FAMS F2
I5 Pavel /Marek/ | SEX M | BIRT = 1975 | FAMC F0
I6 Lucie /Marková/ | SEX F | BIRT = 1978 | FAMC F0
I7 Ondřej /Beneš/ | SEX M | BIRT = 1986 | FAMC F1
I8 Klára /Marková/ | SEX F | BIRT = 1994 | FAMC F2
F0 HUSB I1 | WIFE I2 | CHIL I5 | CHIL I6 | MARR = 8 JUN 1974 | DIV = 1981
F1 HUSB I1 | WIFE I3 | CHIL I7
F2 HUSB I1 | WIFE I4 | CHIL I8 | MARR = 5 SEP 1992
`,
  Sirsi: `
I1 Karel /Dvořák/ | SEX M | BIRT = 1888 | DEAT = 1958 | FAMC F0 | FAMS F1
I2 František /Dvořák/ | SEX M | BIRT = 1860 | DEAT = 1930 | FAMS F0
I3 Marie /Nová/ | SEX F | BIRT = 1865 | DEAT = 1935 | FAMS F0
I4 Anna /Tichá/ | SEX F | BIRT = 1891 | DEAT = 1961 | FAMS F1
I5 Vojtěch /Dvořák/ | SEX M | BIRT = 1915 | DEAT = 1985 | FAMC F1
I6 Antonín /Dvořák/ | SEX M | BIRT = 1890 | DEAT = 1960 | FAMC F0 | FAMS F3
I7 Alois /Malý/ | SEX M | BIRT = 1866 | DEAT = 1936 | FAMS F2
I8 Terezie /Horká/ | SEX F | BIRT = 1870 | DEAT = 1940 | FAMS F2
I9 Božena /Malá/ | SEX F | BIRT = 1895 | DEAT = 1965 | FAMC F2 | FAMS F3
I10 Ludmila /Dvořáková/ | SEX F | BIRT = 1923 | DEAT = 1993 | FAMC F3
I11 Jindřich /Dvořák/ | SEX M | BIRT = 1921 | DEAT = 1991 | FAMC F3 | FAMS F4
I12 Pavel /Dvořák/ | SEX M | BIRT = 1948 | FAMC F4
I13 Lenka /Dvořáková/ | SEX F | BIRT = 1951 | FAMC F4
I14 Matěj /Král/ | SEX M | BIRT = 1862 | DEAT = 1932 | FAMS F5
I15 Barbora /Jílková/ | SEX F | BIRT = 1868 | DEAT = 1938 | FAMS F5
I16 Josef /Král/ | SEX M | BIRT = 1893 | DEAT = 1963 | FAMC F5 | FAMS F6
I17 Hana /Králová/ | SEX F | BIRT = 1924 | DEAT = 1994 | FAMC F6 | FAMS F4
I18 Jaroslav /Král/ | SEX M | BIRT = 1928 | DEAT = 1998 | FAMC F6
I19 Václav /Veselý/ | SEX M | BIRT = 1871 | DEAT = 1941 | FAMS F7
I20 Kateřina /Bílá/ | SEX F | BIRT = 1874 | DEAT = 1944 | FAMS F7
I21 Růžena /Veselá/ | SEX F | BIRT = 1899 | DEAT = 1969 | FAMC F7 | FAMS F6
I22 Emilie /Veselá/ | SEX F | BIRT = 1902 | DEAT = 1972 | FAMC F7 | FAMS F8
I23 Otakar /Sova/ | SEX M | BIRT = 1900 | DEAT = 1970 | FAMS F8
I24 Zdeňka /Sovová/ | SEX F | BIRT = 1927 | DEAT = 1997 | FAMC F8
F0 HUSB I2 | WIFE I3 | CHIL I1 | CHIL I6 | MARR = 3 MAY 1887
F1 HUSB I1 | WIFE I4 | CHIL I5 | MARR = 2 JUL 1913
F2 HUSB I7 | WIFE I8 | CHIL I9 | MARR = 9 NOV 1892
F3 HUSB I6 | WIFE I9 | CHIL I11 | CHIL I10 | MARR = 5 FEB 1919
F4 HUSB I11 | WIFE I17 | CHIL I12 | CHIL I13 | MARR = 14 SEP 1946
F5 HUSB I14 | WIFE I15 | CHIL I16 | MARR = 1 MAR 1890
F6 HUSB I16 | WIFE I21 | CHIL I17 | CHIL I18 | MARR = 8 JUN 1922
F7 HUSB I19 | WIFE I20 | CHIL I21 | CHIL I22 | MARR = 6 OCT 1897
F8 HUSB I23 | WIFE I22 | CHIL I24 | MARR = 4 APR 1925
`,
};
/** Starší Dvořákovi a Horákovi; různě psaná místa a osoba zapsaná dvakrát (Jan a Johann Šimek). */
TREES.Rozrostlí = DVORAKOVI + DEEPER;
/** Děti, které zemřely malé, a celá data místo roků: pro statistiku. */
TREES.Statistika = (() => {
  const months = "JAN FEB MAR APR MAY JUN JUL AUG SEP OCT NOV DEC".split(" ");
  let n = 0;
  const full = (line) =>
    /^I[23]\d /.test(line)
      ? line.replace(/(BIRT|DEAT) = (\d{4}),/g, (m, tag, year) => `${tag} = ${(++n * 7) % 27 + 1} ${months[(n * 5) % 12]} ${year},`)
      : line;
  const children = [
    ["K1", "Vojtěch /Horák/", "M", "14 APR 1878", "2 JUL 1878", "F21", "Jihlava"],
    ["K2", "Anežka /Horáková/", "F", "8 SEP 1881", "19 FEB 1885", "F21", "Jihlava"],
    ["K3", "Jan /Veselý/", "M", "3 JAN 1883", "5 JAN 1883", "F22", "Polná"],
    ["K4", "Alžběta /Veselá/", "F", "27 NOV 1890", "11 OCT 1899", "F22", "Polná"],
    ["K5", "František /Horák/", "M", "21 MAY 1886", "30 MAR 1887", "F21", "Jihlava"],
  ];
  return (TREES.Rozrostlí + children.map(([id, name, sex, birth, death, parents, place]) => `${id} ${name} | SEX ${sex} | BIRT = ${birth}, ${place} | DEAT = ${death}, ${place} | FAMC ${parents}`).join("\n"))
    .split("\n").map(full).join("\n")
    .replace(/^F21 .*/m, "$& | CHIL K1 | CHIL K2 | CHIL K5").replace(/^F22 .*/m, "$& | CHIL K3 | CHIL K4");
})();
/** Vějíř: k Rozrostlým dopočítané další generace předků, někde s mezerami. */
TREES.Vějíř = (() => {
  let seed = 11;
  const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const pick = (list) => list[Math.floor(random() * list.length)];
  const men = "Jan Josef Karel František Václav Antonín Pavel Tomáš Jakub Matěj Vojtěch Jiří Ondřej Martin Šimon".split(" ");
  const women = "Anna Marie Eva Hana Kateřina Barbora Rozálie Veronika Alžběta Magdalena Terezie Johana Ludmila Božena Dorota".split(" ");
  const surnames = "Novák/Nováková Veselý/Veselá Malý/Malá Bílý/Bílá Krátký/Krátká Šimek/Šimková Kubát/Kubátová Zeman/Zemanová Říha/Říhová Pešek/Pešková Beran/Beranová Vlk/Vlková Sýkora/Sýkorová Holub/Holubová".split(" ").map((s) => s.split("/"));
  const lines = TREES.Rozrostlí.split("\n");
  let id = 100;
  const up = (child, man, year, depth) => {
    if (depth > 8 || (depth > 4 && random() < 0.3)) return "";
    const [f, h, w] = [`F${++id}`, `I${++id}`, `I${++id}`];
    const wife = pick(surnames);
    const [hy, wy] = [year - 24 - Math.floor(random() * 10), year - 21 - Math.floor(random() * 9)];
    const add = (who, name, sex, y, own) => {
      const parents = up(who, own, y, depth + 1);
      lines.push(`${who} ${name} | SEX ${sex} | BIRT = ${y} | DEAT = ${y + 45 + Math.floor(random() * 35)} | FAMS ${f}${parents && ` | FAMC ${parents}`}`);
    };
    add(h, `${pick(men)} /${man[0]}/`, "M", hy, man);
    add(w, `${pick(women)} /${man[1]}/${wife[1]}/`, "F", wy, wife);
    lines.push(`${f} HUSB ${h} | WIFE ${w} | CHIL ${child} | MARR = ${year - 1}`);
    return f;
  };
  for (let i = 0; i < lines.length; i++) {
    const m = /^(I\d+) \S+ \/([^/]+)\/(?:([^/]+)\/)?.*SEX (.).*BIRT = (?:.*?)(\d{4})/.exec(lines[i]);
    if (!m || +m[1].slice(1) >= 40 || lines[i].includes("FAMC") || m[1] === "I37") continue;
    const own = m[3] ?? m[2];
    const man = surnames.find((s) => s.includes(own)) ?? [own.replace(/ová$/, "").replace(/á$/, "ý"), own];
    const parents = up(m[1], m[4] === "M" && !surnames.some((s) => s[0] === own) ? [own, own.replace(/ek$/, "k") + "ová"] : man, +m[5], 5);
    if (parents) lines[i] += ` | FAMC ${parents}`;
  }
  return lines.join("\n");
})();

/** Matrika N → Register B …; v jazycích, kde se kniha jmenuje jinak. */
const book = (title) => title.replace(/^Matrika [NOZ] /, (m) => `${data(m.trim())} `);
/** Přidá nebo změní rodokmen (další řádky, nebo úprava celého textu). */
export const addTree = (name, text) => (TREES[name] = typeof text === "function" ? text(TREES) : text);

/** Soubor GEDCOM z řádků rodokmenu; fotky hledá ve složce `photos`. */
export function gedcom(name, photos = "") {
  // „PHOTO dom.jpg 1930 Dům v Telči // komentář“; „portrét:“ nebo „listina:“ před jménem souboru
  const album = (text) => {
    const [, kind, file, year, title, note] = /^(?:(\S+):)?(\S+)(?: (\d{4}))? (.*?)(?: \/\/ (.*))?$/.exec(text);
    return ["1 OBJE", `2 FILE ${photos}/${file}`, "3 FORM jpg", `4 TYPE ${kind === "listina" ? "document" : "photo"}`, `2 TITL ${data(title)}`,
      ...(year ? [`2 _YEAR ${year}`] : []), ...(kind === "portrét" ? ["2 _PRIM Y"] : []), ...(note ? [`2 NOTE ${data(note)}`] : [])];
  };
  const photo = (level, text) => {
    const [, file, title, box] = /^(\S+) (.*?)(?: \[([\d ]+)\])?$/.exec(text);
    const crop = box ? [`${level + 1} _CROP`, ...box.split(" ").map((v, i) => `${level + 2} ${["LEFT", "TOP", "WIDTH", "HEIGHT"][i]} ${v}`)] : [];
    return [`${level} OBJE`, `${level + 1} FILE ${photos}/${file}`, `${level + 1} TITL ${data(title)}`, ...crop];
  };
  const out = ["0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8"];
  for (const line of TREES[name].split("\n")) {
    const m = /^([A-Z]\w*) (.*)$/.exec(line.trim());
    if (!m) continue;
    const [, id, rest] = m;
    const parts = rest.split(" | ");
    const person = /^(.*?) ?\/(.*?)\/(?:(.*?)\/)?$/.exec(parts[0]);
    const kind = person ? "INDI" : parts[0].startsWith("TITL") ? "SOUR" : /^[A-Z_]{4} ?/.test(parts[0]) ? "FAM" : "REPO";
    out.push(`0 @${id}@ ${kind}`);
    if (kind === "REPO") {
      out.push(`1 NAME ${parts[0]}`);
      continue;
    }
    if (person) {
      const [, given, surname, maiden] = person;
      parts.shift();
      for (const n of [given, surname, maiden]) if (n) names.add(n);
      out.push(`1 NAME ${given} /${surname}/`);
      if (maiden) out.push(`1 NAME ${given} /${maiden}/`, "2 TYPE birth");
    }
    for (const whole of parts) {
      const [part, ...images] = whole.split(" #");
      const [, tag, value = "", date, source, page, text] = /^(\w+)(?: (?!=)(.*?))?(?: ?= ?([^^]*?))?(?: \^(\w+) ([^:]*?)(?: : (.*))?)?$/.exec(part);
      if (tag === "NOTE") out.push(...data(value).split("¶").map((l, i) => (i ? `2 CONT ${l}` : `1 NOTE ${l}`)));
      else if (tag === "PHOTO") out.push(...album(value));
      else if (tag === "FACT") out.push(`1 FACT ${value.split("~")[1]}`, `2 TYPE ${data(value.split("~")[0])}`);
      else if (/^(FAM[CS]|HUSB|WIFE|CHIL)$/.test(tag)) out.push(`1 ${tag} @${value}@`);
      else if (tag === "TITL") out.push(`1 TITL ${book(data(value))}`);
      else if (tag === "REPO") out.push(`1 REPO @${value.split(" ")[0]}@`, `2 CALN ${value.split(" ").slice(1).join(" ")}`);
      else {
        out.push(`1 ${tag}${value ? ` ${data(value)}` : date === undefined && tag !== "SEX" ? " Y" : ""}`);
        const [when, ...where] = (date ?? "").split(",").map((s) => s.trim());
        if (when) out.push(`2 DATE ${when}`);
        if (where.length) out.push(`2 PLAC ${where.join(", ")}`);
        if (source) out.push(`2 SOUR @${source}@`, `3 PAGE ${page}`);
        if (text) out.push("3 DATA", `4 TEXT ${data(text)}`);
        for (const image of images) out.push(...photo(source ? 3 : 2, image));
      }
    }
  }
  return `${out.join("\n")}\n0 TRLR\n`;
}
