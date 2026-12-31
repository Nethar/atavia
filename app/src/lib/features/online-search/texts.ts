// Texty okna Hledat online (karta osoby). Názvy archivů jsou úřední české názvy
// a přicházejí z jádra; servery se jmenují stejně ve všech jazycích.
import { localized } from "$lib/i18n";

type Range = [number, number] | null;

export const tx = localized({
  cs: {
    /** Tlačítko na kartě osoby. */
    menu: "Hledat online",
    menuTitle: "Kde osobu hledat na internetu: matriky archivu podle místa narození, sňatku a úmrtí a rodopisné servery s vyplněným jménem",
    title: "Hledat online",
    noPerson: "Nejdřív vyberte osobu.",
    noName: "Osoba bez jména",
    born: (from: number, to: number) => (from === to ? `nar. ${from}` : `nar. ${from}–${to}`),
    registers: "Matriky",
    archiveFor: (municipality: string, area: string) =>
      `Matriky pro obec ${municipality}${area ? ` (${area})` : ""} má digitalizované archiv:`,
    archiveHint: (municipality: string, records: string[]) =>
      `V portálu archivu najděte knihy fary, kam patřila obec ${municipality}` +
      (records.length ? `, a v nich ${records.join(", ")}.` : "."),
    /** Co v knihách hledat (roky nemusí být známé); vypisuje se do archiveHint. */
    records: {
      birth: (range: Range) => `narození${range ? ` z let ${range[0]}–${range[1]}` : ""}`,
      marriage: (range: Range) => `oddané${range ? ` z let ${range[0]}–${range[1]}` : ""}`,
      death: (range: Range) => `zemřelé${range ? ` z let ${range[0]}–${range[1]}` : ""}`,
    },
    /** Jednou pro všechny archivy v okně. */
    viewingFree: "Prohlížení je zdarma, některé portály chtějí bezplatnou registraci.",
    openRegisters: "Otevřít matriky",
    borderHint: "Obce u hranic krajů mohou mít matriky v sousedním archivu.",
    /** Slovenské církevní matriky; vedle textu je tlačítko na FamilySearch. */
    slovakia: (municipality: string, records: string[]) =>
      `Církevní matriky${municipality ? ` pro obec ${municipality}` : ""} jsou digitalizované na FamilySearch` +
      (records.length ? `. Hledejte v nich ${records.join(", ")}.` : "."),
    /** Zápisy po zavedení státních matrik v Uhrách. */
    slovakiaCivil: (municipality: string, archive: string) =>
      `Od 1. října 1895 vedly zápisy státní matriky a ty na internetu většinou nejsou. O výpis požádejte matriční úrad, pod který ${municipality || "obec"} patří.` +
      (archive ? ` Starší knihy přebírá ${archive}.` : ""),
    /** Polská obec; pak věta podle záboru, ke kterému patřila. */
    poland: (municipality: string, area: string) => `Zápisy pro obec ${municipality}${area ? ` (${area})` : ""} bývají ve státním archivu nebo v archivu diecéze.`,
    partitions: {
      russian: "Obec patřila k ruskému záboru: od roku 1808 jsou zápisy zároveň civilní a psané polsky, od roku 1868 rusky.",
      austrian: "Obec patřila k rakouskému záboru: matriky vedly fary, většinou latinsky.",
      prussian: "Obec patřila k pruskému záboru nebo přímo k Prusku: církevní matriky jsou latinsky nebo německy, od 1. října 1874 vedly zápisy státní matriční úřady, německy.",
    },
    polandRecords: (records: string[]) => `Hledejte: ${records.join(", ")}.`,
    polandOffice: "Narození z posledních 100 let a sňatky a úmrtí z posledních 80 let má matriční úřad obce (urząd stanu cywilnego).",
    /** Tlačítko do rejstříku Geneteka u jedné události. */
    geneteka: (event: string) => `Geneteka: ${event}`,
    genetekaHint: "Geneteka je rejstřík přepsaných zápisů, zdarma. Když v ní zápis není, zkuste snímky knih státních archivů.",
    /** Tlačítko na portál státních archivů. */
    polishScans: "Snímky knih",
    noPlace: "Místo narození, sňatku ani úmrtí není vyplněné, takže nejde určit archiv. Hledat můžete na serverech níže.",
    unknownPlace: (place: string) =>
      `Místo „${place}“ není v seznamu obcí Česka, Slovenska a Polska, takže archiv nejde určit. Matriky bývají v archivu kraje, kam místo patřilo.`,
    sitesHeading: "Rodopisné servery",
    privacy: "Odkaz obsahuje jen jméno, roky a místo hledané osoby a otevře se v prohlížeči.",
    sites: {
      familysearch: { name: "FamilySearch", about: "přepsané matriky a sčítání z celého světa, zdarma s registrací" },
      "familysearch-sk": { name: "Matriky Slovenska", about: "digitalizované slovenské matriky na FamilySearch" },
      myheritage: { name: "MyHeritage", about: "rodokmeny ostatních uživatelů, část záznamů je placená" },
      geni: { name: "Geni", about: "společný rodokmen celého světa" },
      kdejsme: { name: "Kde jsme", about: "kde v Česku dnes žijí lidé s tímto příjmením" },
      nazwiska: { name: "Nazwiska polskie", about: "kde v Polsku dnes žijí lidé s tímto příjmením" },
    },
  },
  sk: {
    menu: "Hľadať online",
    menuTitle: "Kde osobu hľadať na internete: matriky archívu podľa miesta narodenia, sobáša a úmrtia a genealogické servery s vyplneným menom",
    title: "Hľadať online",
    noPerson: "Najprv vyberte osobu.",
    noName: "Osoba bez mena",
    born: (from: number, to: number) => (from === to ? `nar. ${from}` : `nar. ${from}–${to}`),
    registers: "Matriky",
    archiveFor: (municipality: string, area: string) =>
      `Matriky pre obec ${municipality}${area ? ` (${area})` : ""} má digitalizované archív:`,
    archiveHint: (municipality: string, records: string[]) =>
      `Na portáli archívu nájdite knihy fary, kam patrila obec ${municipality}` +
      (records.length ? `, a v nich ${records.join(", ")}.` : "."),
    records: {
      birth: (range: Range) => `narodenia${range ? ` z rokov ${range[0]}–${range[1]}` : ""}`,
      marriage: (range: Range) => `sobáše${range ? ` z rokov ${range[0]}–${range[1]}` : ""}`,
      death: (range: Range) => `úmrtia${range ? ` z rokov ${range[0]}–${range[1]}` : ""}`,
    },
    viewingFree: "Prezeranie je zadarmo, niektoré portály chcú bezplatnú registráciu.",
    openRegisters: "Otvoriť matriky",
    borderHint: "Obce pri hraniciach krajov môžu mať matriky v susednom archíve.",
    slovakia: (municipality: string, records: string[]) =>
      `Cirkevné matriky${municipality ? ` pre obec ${municipality}` : ""} sú digitalizované na FamilySearch` +
      (records.length ? `. Hľadajte v nich ${records.join(", ")}.` : "."),
    slovakiaCivil: (municipality: string, archive: string) =>
      `Od 1. októbra 1895 viedli zápisy štátne matriky a tie na internete väčšinou nie sú. O výpis požiadajte matričný úrad, pod ktorý ${municipality || "obec"} patrí.` +
      (archive ? ` Staršie knihy preberá ${archive}.` : ""),
    poland: (municipality: string, area: string) => `Zápisy pre obec ${municipality}${area ? ` (${area})` : ""} bývajú v štátnom archíve alebo v archíve diecézy.`,
    partitions: {
      russian: "Obec patrila k ruskému záboru: od roku 1808 sú zápisy zároveň civilné a písané po poľsky, od roku 1868 po rusky.",
      austrian: "Obec patrila k rakúskemu záboru: matriky viedli fary, väčšinou po latinsky.",
      prussian: "Obec patrila k pruskému záboru alebo priamo k Prusku: cirkevné matriky sú po latinsky alebo po nemecky, od 1. októbra 1874 viedli zápisy štátne matričné úrady, po nemecky.",
    },
    polandRecords: (records: string[]) => `Hľadajte: ${records.join(", ")}.`,
    polandOffice: "Narodenia z posledných 100 rokov a sobáše a úmrtia z posledných 80 rokov má matričný úrad obce (urząd stanu cywilnego).",
    geneteka: (event: string) => `Geneteka: ${event}`,
    genetekaHint: "Geneteka je register prepísaných zápisov, zadarmo. Keď v nej zápis nie je, skúste snímky kníh štátnych archívov.",
    polishScans: "Snímky kníh",
    noPlace: "Miesto narodenia, sobáša ani úmrtia nie je vyplnené, takže sa nedá určiť archív. Hľadať môžete na serveroch nižšie.",
    unknownPlace: (place: string) =>
      `Miesto „${place}“ nie je v zozname obcí Česka, Slovenska a Poľska, takže archív sa nedá určiť. Matriky bývajú v archíve kraja, kam miesto patrilo.`,
    sitesHeading: "Genealogické servery",
    privacy: "Odkaz obsahuje len meno, roky a miesto hľadanej osoby a otvorí sa v prehliadači.",
    sites: {
      familysearch: { name: "FamilySearch", about: "prepísané matriky a sčítania z celého sveta, zadarmo s registráciou" },
      "familysearch-sk": { name: "Matriky Slovenska", about: "digitalizované slovenské matriky na FamilySearch" },
      myheritage: { name: "MyHeritage", about: "rodokmene ostatných používateľov, časť záznamov je platená" },
      geni: { name: "Geni", about: "spoločný rodokmeň celého sveta" },
      kdejsme: { name: "Kde jsme", about: "kde v Česku dnes žijú ľudia s týmto priezviskom" },
      nazwiska: { name: "Nazwiska polskie", about: "kde v Poľsku dnes žijú ľudia s týmto priezviskom" },
    },
  },
  en: {
    menu: "Search online",
    menuTitle: "Where to look for this person online: parish registers in the archives for the places of birth, marriage and death, and genealogy sites with the name filled in",
    title: "Search online",
    noPerson: "Select a person first.",
    noName: "Unnamed person",
    born: (from: number, to: number) => (from === to ? `b. ${from}` : `b. ${from}–${to}`),
    registers: "Parish registers",
    archiveFor: (municipality: string, area: string) =>
      `The parish registers for ${municipality}${area ? ` (${area})` : ""} are digitised by:`,
    archiveHint: (municipality: string, records: string[]) =>
      `In the archive's portal, find the books of the parish that ${municipality} belonged to` +
      (records.length ? ` and look for ${records.join(", ")}.` : "."),
    records: {
      birth: (range: Range) => `births${range ? ` in ${range[0]}–${range[1]}` : ""}`,
      marriage: (range: Range) => `marriages${range ? ` in ${range[0]}–${range[1]}` : ""}`,
      death: (range: Range) => `deaths${range ? ` in ${range[0]}–${range[1]}` : ""}`,
    },
    viewingFree: "Viewing is free; some portals ask for a free registration.",
    openRegisters: "Open parish registers",
    borderHint: "Villages near regional borders may have their registers in the neighbouring archive.",
    slovakia: (municipality: string, records: string[]) =>
      `Parish registers${municipality ? ` for ${municipality}` : ""} are digitised on FamilySearch` +
      (records.length ? `. Look for ${records.join(", ")}.` : "."),
    slovakiaCivil: (municipality: string, archive: string) =>
      `From 1 October 1895 records were kept by civil registry offices, and most of those are not online. Ask the registry office (matričný úrad) responsible for ${municipality || "the municipality"} for an extract.` +
      (archive ? ` Older volumes are handed over to ${archive}.` : ""),
    poland: (municipality: string, area: string) => `Records for ${municipality}${area ? ` (${area})` : ""} are usually kept by a state archive or a diocesan archive.`,
    partitions: {
      russian: "The place was in the Russian partition: from 1808 the records also served as civil records, written in Polish and from 1868 in Russian.",
      austrian: "The place was in the Austrian partition: registers were kept by the parishes, mostly in Latin.",
      prussian: "The place was in the Prussian partition or in Prussia itself: church registers are in Latin or German; from 1 October 1874 records were kept in German by civil registry offices.",
    },
    polandRecords: (records: string[]) => `Look for: ${records.join(", ")}.`,
    polandOffice: "Births from the last 100 years and marriages and deaths from the last 80 years are held by the local civil registry office (urząd stanu cywilnego).",
    geneteka: (event: string) => `Geneteka: ${event}`,
    genetekaHint: "Geneteka is a free index of transcribed records. If the record is not there, try the scanned books of the state archives.",
    polishScans: "Scanned books",
    noPlace: "No place of birth, marriage or death is filled in, so the archive cannot be determined. You can still search the sites below.",
    unknownPlace: (place: string) =>
      `“${place}” is not in the list of Czech, Slovak and Polish places, so the archive cannot be determined. Registers are usually kept by the archive of the region the place belonged to.`,
    sitesHeading: "Genealogy sites",
    privacy: "The link contains only the person's name, years and place, and opens in your browser.",
    sites: {
      familysearch: { name: "FamilySearch", about: "indexed parish registers and censuses worldwide, free with registration" },
      "familysearch-sk": { name: "Slovak registers", about: "digitised Slovak parish registers on FamilySearch" },
      myheritage: { name: "MyHeritage", about: "other users' family trees; some records are paid" },
      geni: { name: "Geni", about: "a shared world family tree" },
      kdejsme: { name: "Kde jsme", about: "where people with this surname live in Czechia today" },
      nazwiska: { name: "Nazwiska polskie", about: "where people with this surname live in Poland today" },
    },
  },
  de: {
    menu: "Online suchen",
    menuTitle: "Wo man die Person im Internet sucht: Kirchenbücher im Archiv des Geburts-, Heirats- und Sterbeorts und Genealogie-Seiten mit ausgefülltem Namen",
    title: "Online suchen",
    noPerson: "Wählen Sie zuerst eine Person aus.",
    noName: "Person ohne Namen",
    born: (from: number, to: number) => (from === to ? `geb. ${from}` : `geb. ${from}–${to}`),
    registers: "Kirchenbücher",
    archiveFor: (municipality: string, area: string) =>
      `Die Kirchenbücher für ${municipality}${area ? ` (${area})` : ""} hat folgendes Archiv digitalisiert:`,
    archiveHint: (municipality: string, records: string[]) =>
      `Suchen Sie im Portal des Archivs die Bücher der Pfarrei, zu der ${municipality} gehörte` +
      (records.length ? `, und darin ${records.join(", ")}.` : "."),
    records: {
      birth: (range: Range) => `die Geburten${range ? ` der Jahre ${range[0]}–${range[1]}` : ""}`,
      marriage: (range: Range) => `die Heiraten${range ? ` der Jahre ${range[0]}–${range[1]}` : ""}`,
      death: (range: Range) => `die Sterbefälle${range ? ` der Jahre ${range[0]}–${range[1]}` : ""}`,
    },
    viewingFree: "Die Einsicht ist kostenlos, manche Portale verlangen eine kostenlose Registrierung.",
    openRegisters: "Kirchenbücher öffnen",
    borderHint: "Orte nahe einer Bezirksgrenze können ihre Kirchenbücher im Nachbararchiv haben.",
    slovakia: (municipality: string, records: string[]) =>
      `Die Kirchenbücher${municipality ? ` für ${municipality}` : ""} sind bei FamilySearch digitalisiert` +
      (records.length ? `. Suchen Sie darin: ${records.join(", ")}.` : "."),
    slovakiaCivil: (municipality: string, archive: string) =>
      `Ab dem 1. Oktober 1895 führten Standesämter die Register, und diese sind meist nicht online. Einen Auszug erhalten Sie beim Standesamt (matričný úrad), das für ${municipality || "die Gemeinde"} zuständig ist.` +
      (archive ? ` Ältere Bände übernimmt ${archive}.` : ""),
    poland: (municipality: string, area: string) => `Die Einträge für ${municipality}${area ? ` (${area})` : ""} liegen meist in einem Staatsarchiv oder im Archiv der Diözese.`,
    partitions: {
      russian: "Der Ort gehörte zum russischen Teilungsgebiet: Ab 1808 galten die Einträge auch als zivile Urkunden, auf Polnisch, ab 1868 auf Russisch.",
      austrian: "Der Ort gehörte zum österreichischen Teilungsgebiet: Die Bücher führten die Pfarreien, meist auf Latein.",
      prussian: "Der Ort gehörte zum preußischen Teilungsgebiet oder direkt zu Preußen: Die Kirchenbücher sind lateinisch oder deutsch, ab dem 1. Oktober 1874 führten Standesämter die Register auf Deutsch.",
    },
    polandRecords: (records: string[]) => `Suchen Sie: ${records.join(", ")}.`,
    polandOffice: "Geburten der letzten 100 Jahre sowie Heiraten und Sterbefälle der letzten 80 Jahre hat das Standesamt des Ortes (urząd stanu cywilnego).",
    geneteka: (event: string) => `Geneteka: ${event}`,
    genetekaHint: "Geneteka ist ein kostenloses Verzeichnis abgeschriebener Einträge. Fehlt der Eintrag dort, versuchen Sie die digitalisierten Bücher der Staatsarchive.",
    polishScans: "Digitalisierte Bücher",
    noPlace: "Geburts-, Heirats- und Sterbeort fehlen, daher lässt sich das Archiv nicht bestimmen. Auf den Seiten unten können Sie trotzdem suchen.",
    unknownPlace: (place: string) =>
      `„${place}“ steht nicht im Ortsverzeichnis Tschechiens, der Slowakei und Polens, daher lässt sich das Archiv nicht bestimmen. Kirchenbücher liegen meist im Archiv der Region, zu der der Ort gehörte.`,
    sitesHeading: "Genealogie-Seiten",
    privacy: "Der Link enthält nur Name, Jahre und Ort der Person und öffnet sich im Browser.",
    sites: {
      familysearch: { name: "FamilySearch", about: "indexierte Kirchenbücher und Volkszählungen weltweit, kostenlos mit Registrierung" },
      "familysearch-sk": { name: "Slowakische Kirchenbücher", about: "digitalisierte slowakische Kirchenbücher bei FamilySearch" },
      myheritage: { name: "MyHeritage", about: "Stammbäume anderer Nutzer, ein Teil der Datensätze ist kostenpflichtig" },
      geni: { name: "Geni", about: "ein gemeinsamer Weltstammbaum" },
      kdejsme: { name: "Kde jsme", about: "wo in Tschechien heute Menschen mit diesem Familiennamen leben" },
      nazwiska: { name: "Nazwiska polskie", about: "wo in Polen heute Menschen mit diesem Familiennamen leben" },
    },
  },
  pl: {
    menu: "Szukaj online",
    menuTitle: "Gdzie szukać osoby w internecie: księgi metrykalne w archiwum właściwym dla miejsca urodzenia, ślubu i zgonu oraz serwisy genealogiczne z wpisanym nazwiskiem",
    title: "Szukaj online",
    noPerson: "Najpierw wybierz osobę.",
    noName: "Osoba bez imienia",
    born: (from: number, to: number) => (from === to ? `ur. ${from}` : `ur. ${from}–${to}`),
    registers: "Księgi metrykalne",
    archiveFor: (municipality: string, area: string) =>
      `Księgi metrykalne dla miejscowości ${municipality}${area ? ` (${area})` : ""} zdigitalizowało archiwum:`,
    archiveHint: (municipality: string, records: string[]) =>
      `W portalu archiwum znajdź księgi parafii, do której należała miejscowość ${municipality}` +
      (records.length ? `, a w nich ${records.join(", ")}.` : "."),
    records: {
      birth: (range: Range) => `urodzenia${range ? ` z lat ${range[0]}–${range[1]}` : ""}`,
      marriage: (range: Range) => `śluby${range ? ` z lat ${range[0]}–${range[1]}` : ""}`,
      death: (range: Range) => `zgony${range ? ` z lat ${range[0]}–${range[1]}` : ""}`,
    },
    viewingFree: "Przeglądanie jest bezpłatne, niektóre portale wymagają bezpłatnej rejestracji.",
    openRegisters: "Otwórz księgi metrykalne",
    borderHint: "Miejscowości przy granicach krajów mogą mieć księgi w sąsiednim archiwum.",
    slovakia: (municipality: string, records: string[]) =>
      `Księgi metrykalne${municipality ? ` dla miejscowości ${municipality}` : ""} są zdigitalizowane w FamilySearch` +
      (records.length ? `. Szukaj w nich: ${records.join(", ")}.` : "."),
    slovakiaCivil: (municipality: string, archive: string) =>
      `Od 1 października 1895 r. akta prowadziły urzędy stanu cywilnego i większości z nich nie ma w internecie. O odpis poproś urząd (matričný úrad) właściwy dla miejscowości${municipality ? ` ${municipality}` : ""}.` +
      (archive ? ` Starsze księgi przejmuje ${archive}.` : ""),
    poland: (municipality: string, area: string) => `Akta dla miejscowości ${municipality}${area ? ` (${area})` : ""} są zwykle w archiwum państwowym albo w archiwum diecezjalnym.`,
    partitions: {
      russian: "Miejscowość należała do zaboru rosyjskiego: od 1808 r. akta miały też charakter cywilny i prowadzono je po polsku, od 1868 r. po rosyjsku.",
      austrian: "Miejscowość należała do zaboru austriackiego: księgi prowadziły parafie, najczęściej po łacinie.",
      prussian: "Miejscowość należała do zaboru pruskiego albo bezpośrednio do Prus: księgi kościelne są po łacinie lub po niemiecku, a od 1 października 1874 r. akta prowadziły po niemiecku urzędy stanu cywilnego.",
    },
    polandRecords: (records: string[]) => `Szukaj: ${records.join(", ")}.`,
    polandOffice: "Akta urodzeń z ostatnich 100 lat oraz małżeństw i zgonów z ostatnich 80 lat ma urząd stanu cywilnego.",
    geneteka: (event: string) => `Geneteka: ${event}`,
    genetekaHint: "Geneteka to bezpłatny indeks spisanych akt. Jeśli aktu w niej nie ma, sprawdź skany ksiąg z archiwów państwowych.",
    polishScans: "Skany ksiąg",
    noPlace: "Nie wpisano miejsca urodzenia, ślubu ani zgonu, więc nie da się ustalić archiwum. Możesz szukać w serwisach poniżej.",
    unknownPlace: (place: string) =>
      `Miejscowości „${place}” nie ma w wykazie miejscowości Czech, Słowacji i Polski, więc nie da się ustalić archiwum. Księgi zwykle przechowuje archiwum regionu, do którego należała.`,
    sitesHeading: "Serwisy genealogiczne",
    privacy: "Link zawiera tylko imię, lata i miejsce szukanej osoby i otwiera się w przeglądarce.",
    sites: {
      familysearch: { name: "FamilySearch", about: "zindeksowane księgi i spisy z całego świata, bezpłatnie po rejestracji" },
      "familysearch-sk": { name: "Księgi Słowacji", about: "zdigitalizowane słowackie księgi metrykalne w FamilySearch" },
      myheritage: { name: "MyHeritage", about: "drzewa innych użytkowników, część rekordów jest płatna" },
      geni: { name: "Geni", about: "wspólne drzewo genealogiczne całego świata" },
      kdejsme: { name: "Kde jsme", about: "gdzie w Czechach żyją dziś osoby o tym nazwisku" },
      nazwiska: { name: "Nazwiska polskie", about: "gdzie w Polsce żyją dziś osoby o tym nazwisku" },
    },
  },
  fr: {
    menu: "Rechercher en ligne",
    menuTitle: "Où chercher cette personne en ligne : registres paroissiaux aux archives des lieux de naissance, de mariage et de décès, et sites de généalogie avec le nom prérempli",
    title: "Rechercher en ligne",
    noPerson: "Sélectionnez d'abord une personne.",
    noName: "Personne sans nom",
    born: (from: number, to: number) => (from === to ? `naiss. ${from}` : `naiss. ${from}–${to}`),
    registers: "Registres paroissiaux",
    archiveFor: (municipality: string, area: string) =>
      `Les registres paroissiaux de ${municipality}${area ? ` (${area})` : ""} sont numérisés par :`,
    archiveHint: (municipality: string, records: string[]) =>
      `Dans le portail des archives, cherchez les registres de la paroisse dont dépendait ${municipality}` +
      (records.length ? `, puis ${records.join(", ")}.` : "."),
    records: {
      birth: (range: Range) => `les naissances${range ? ` des années ${range[0]}–${range[1]}` : ""}`,
      marriage: (range: Range) => `les mariages${range ? ` des années ${range[0]}–${range[1]}` : ""}`,
      death: (range: Range) => `les décès${range ? ` des années ${range[0]}–${range[1]}` : ""}`,
    },
    viewingFree: "La consultation est gratuite ; certains portails demandent une inscription gratuite.",
    openRegisters: "Ouvrir les registres",
    borderHint: "Les communes proches d'une limite régionale peuvent avoir leurs registres aux archives voisines.",
    slovakia: (municipality: string, records: string[]) =>
      `Les registres paroissiaux${municipality ? ` de ${municipality}` : ""} sont numérisés sur FamilySearch` +
      (records.length ? `. Cherchez-y : ${records.join(", ")}.` : "."),
    slovakiaCivil: (municipality: string, archive: string) =>
      `À partir du 1er octobre 1895, les actes ont été tenus par l’état civil et la plupart ne sont pas en ligne. Demandez un extrait au bureau d’état civil (matričný úrad) dont dépend ${municipality || "la commune"}.` +
      (archive ? ` Les registres plus anciens sont versés à : ${archive}.` : ""),
    poland: (municipality: string, area: string) => `Les actes de ${municipality}${area ? ` (${area})` : ""} se trouvent en général dans des archives d’État ou des archives diocésaines.`,
    partitions: {
      russian: "La localité relevait de la zone russe : dès 1808 les actes avaient aussi une valeur civile, rédigés en polonais, puis en russe à partir de 1868.",
      austrian: "La localité relevait de la zone autrichienne : les registres étaient tenus par les paroisses, le plus souvent en latin.",
      prussian: "La localité relevait de la zone prussienne ou de la Prusse elle-même : les registres paroissiaux sont en latin ou en allemand ; dès le 1er octobre 1874, l’état civil a tenu les actes en allemand.",
    },
    polandRecords: (records: string[]) => `Cherchez : ${records.join(", ")}.`,
    polandOffice: "Les naissances des 100 dernières années et les mariages et décès des 80 dernières années sont au bureau d’état civil de la commune (urząd stanu cywilnego).",
    geneteka: (event: string) => `Geneteka: ${event}`,
    genetekaHint: "Geneteka est un index gratuit d’actes retranscrits. Si l’acte n’y est pas, essayez les registres numérisés des archives d’État.",
    polishScans: "Registres numérisés",
    noPlace: "Aucun lieu de naissance, de mariage ou de décès n'est renseigné : impossible de déterminer les archives. Vous pouvez chercher sur les sites ci-dessous.",
    unknownPlace: (place: string) =>
      `« ${place} » ne figure pas dans la liste des localités tchèques, slovaques et polonaises : impossible de déterminer les archives. Les registres sont en général conservés aux archives de la région dont dépendait le lieu.`,
    sitesHeading: "Sites de généalogie",
    privacy: "Le lien ne contient que le nom, les années et le lieu de la personne et s'ouvre dans le navigateur.",
    sites: {
      familysearch: { name: "FamilySearch", about: "registres et recensements indexés du monde entier, gratuit avec inscription" },
      "familysearch-sk": { name: "Registres slovaques", about: "registres paroissiaux slovaques numérisés sur FamilySearch" },
      myheritage: { name: "MyHeritage", about: "arbres d'autres utilisateurs, une partie des actes est payante" },
      geni: { name: "Geni", about: "un arbre généalogique mondial partagé" },
      kdejsme: { name: "Kde jsme", about: "où vivent aujourd'hui en Tchéquie les porteurs de ce nom" },
      nazwiska: { name: "Nazwiska polskie", about: "où vivent aujourd’hui en Pologne les porteurs de ce nom" },
    },
  },
  pt: {
    menu: "Pesquisar online",
    menuTitle: "Onde procurar esta pessoa na internet: registos paroquiais no arquivo dos locais de nascimento, casamento e óbito e sites de genealogia com o nome preenchido",
    title: "Pesquisar online",
    noPerson: "Selecione primeiro uma pessoa.",
    noName: "Pessoa sem nome",
    born: (from: number, to: number) => (from === to ? `n. ${from}` : `n. ${from}–${to}`),
    registers: "Registos paroquiais",
    archiveFor: (municipality: string, area: string) =>
      `Os registos paroquiais de ${municipality}${area ? ` (${area})` : ""} foram digitalizados pelo arquivo:`,
    archiveHint: (municipality: string, records: string[]) =>
      `No portal do arquivo, procure os livros da paróquia a que pertencia ${municipality}` +
      (records.length ? ` e, neles, ${records.join(", ")}.` : "."),
    records: {
      birth: (range: Range) => `os nascimentos${range ? ` de ${range[0]}–${range[1]}` : ""}`,
      marriage: (range: Range) => `os casamentos${range ? ` de ${range[0]}–${range[1]}` : ""}`,
      death: (range: Range) => `os óbitos${range ? ` de ${range[0]}–${range[1]}` : ""}`,
    },
    viewingFree: "A consulta é gratuita; alguns portais pedem um registo gratuito.",
    openRegisters: "Abrir registos paroquiais",
    borderHint: "Localidades perto dos limites regionais podem ter os registos no arquivo vizinho.",
    slovakia: (municipality: string, records: string[]) =>
      `Os registos paroquiais${municipality ? ` de ${municipality}` : ""} estão digitalizados no FamilySearch` +
      (records.length ? `. Procure neles: ${records.join(", ")}.` : "."),
    slovakiaCivil: (municipality: string, archive: string) =>
      `A partir de 1 de outubro de 1895, os registos passaram para o registo civil e a maioria não está online. Peça uma certidão à conservatória (matričný úrad) responsável por ${municipality || "essa localidade"}.` +
      (archive ? ` Os livros mais antigos são entregues a: ${archive}.` : ""),
    poland: (municipality: string, area: string) => `Os registos de ${municipality}${area ? ` (${area})` : ""} costumam estar num arquivo do Estado ou no arquivo da diocese.`,
    partitions: {
      russian: "A localidade pertencia à zona russa: desde 1808 os registos tinham também valor civil, em polaco, e desde 1868 em russo.",
      austrian: "A localidade pertencia à zona austríaca: os livros eram mantidos pelas paróquias, quase sempre em latim.",
      prussian: "A localidade pertencia à zona prussiana ou à própria Prússia: os livros paroquiais estão em latim ou alemão; desde 1 de outubro de 1874 os registos eram feitos em alemão pelo registo civil.",
    },
    polandRecords: (records: string[]) => `Procure: ${records.join(", ")}.`,
    polandOffice: "Os nascimentos dos últimos 100 anos e os casamentos e óbitos dos últimos 80 anos estão no registo civil da localidade (urząd stanu cywilnego).",
    geneteka: (event: string) => `Geneteka: ${event}`,
    genetekaHint: "A Geneteka é um índice gratuito de registos transcritos. Se o registo não estiver lá, experimente os livros digitalizados dos arquivos do Estado.",
    polishScans: "Livros digitalizados",
    noPlace: "Nenhum local de nascimento, casamento ou óbito está preenchido, por isso não é possível determinar o arquivo. Pode pesquisar nos sites abaixo.",
    unknownPlace: (place: string) =>
      `“${place}” não consta da lista de localidades da Chéquia, da Eslováquia e da Polónia, por isso não é possível determinar o arquivo. Os registos costumam estar no arquivo da região a que o local pertencia.`,
    sitesHeading: "Sites de genealogia",
    privacy: "A ligação contém apenas o nome, os anos e o local da pessoa e abre no navegador.",
    sites: {
      familysearch: { name: "FamilySearch", about: "registos paroquiais e censos indexados de todo o mundo, grátis com registo" },
      "familysearch-sk": { name: "Registos eslovacos", about: "registos paroquiais eslovacos digitalizados no FamilySearch" },
      myheritage: { name: "MyHeritage", about: "árvores de outros utilizadores; parte dos registos é paga" },
      geni: { name: "Geni", about: "uma árvore genealógica mundial partilhada" },
      kdejsme: { name: "Kde jsme", about: "onde vivem hoje na Chéquia pessoas com este apelido" },
      nazwiska: { name: "Nazwiska polskie", about: "onde vivem hoje na Polónia pessoas com este apelido" },
    },
  },
});
