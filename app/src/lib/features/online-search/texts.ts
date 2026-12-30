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
    noPlace: "Místo narození, sňatku ani úmrtí není vyplněné, takže nejde určit archiv. Hledat můžete na serverech níže.",
    unknownPlace: (place: string) =>
      `Místo „${place}“ není v seznamu obcí Česka a Slovenska, takže archiv nejde určit. Matriky bývají v archivu kraje, kam místo patřilo.`,
    sitesHeading: "Rodopisné servery",
    privacy: "Odkaz obsahuje jen jméno, roky a místo hledané osoby a otevře se v prohlížeči.",
    sites: {
      familysearch: { name: "FamilySearch", about: "přepsané matriky a sčítání z celého světa, zdarma s registrací" },
      "familysearch-sk": { name: "Matriky Slovenska", about: "digitalizované slovenské matriky na FamilySearch" },
      myheritage: { name: "MyHeritage", about: "rodokmeny ostatních uživatelů, část záznamů je placená" },
      geni: { name: "Geni", about: "společný rodokmen celého světa" },
      kdejsme: { name: "Kde jsme", about: "kde v Česku dnes žijí lidé s tímto příjmením" },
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
    noPlace: "Miesto narodenia, sobáša ani úmrtia nie je vyplnené, takže sa nedá určiť archív. Hľadať môžete na serveroch nižšie.",
    unknownPlace: (place: string) =>
      `Miesto „${place}“ nie je v zozname obcí Česka a Slovenska, takže archív sa nedá určiť. Matriky bývajú v archíve kraja, kam miesto patrilo.`,
    sitesHeading: "Genealogické servery",
    privacy: "Odkaz obsahuje len meno, roky a miesto hľadanej osoby a otvorí sa v prehliadači.",
    sites: {
      familysearch: { name: "FamilySearch", about: "prepísané matriky a sčítania z celého sveta, zadarmo s registráciou" },
      "familysearch-sk": { name: "Matriky Slovenska", about: "digitalizované slovenské matriky na FamilySearch" },
      myheritage: { name: "MyHeritage", about: "rodokmene ostatných používateľov, časť záznamov je platená" },
      geni: { name: "Geni", about: "spoločný rodokmeň celého sveta" },
      kdejsme: { name: "Kde jsme", about: "kde v Česku dnes žijú ľudia s týmto priezviskom" },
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
    noPlace: "No place of birth, marriage or death is filled in, so the archive cannot be determined. You can still search the sites below.",
    unknownPlace: (place: string) =>
      `“${place}” is not in the list of Czech and Slovak municipalities, so the archive cannot be determined. Registers are usually kept by the archive of the region the place belonged to.`,
    sitesHeading: "Genealogy sites",
    privacy: "The link contains only the person's name, years and place, and opens in your browser.",
    sites: {
      familysearch: { name: "FamilySearch", about: "indexed parish registers and censuses worldwide, free with registration" },
      "familysearch-sk": { name: "Slovak registers", about: "digitised Slovak parish registers on FamilySearch" },
      myheritage: { name: "MyHeritage", about: "other users' family trees; some records are paid" },
      geni: { name: "Geni", about: "a shared world family tree" },
      kdejsme: { name: "Kde jsme", about: "where people with this surname live in Czechia today" },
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
    noPlace: "Geburts-, Heirats- und Sterbeort fehlen, daher lässt sich das Archiv nicht bestimmen. Auf den Seiten unten können Sie trotzdem suchen.",
    unknownPlace: (place: string) =>
      `„${place}“ steht nicht im Ortsverzeichnis Tschechiens und der Slowakei, daher lässt sich das Archiv nicht bestimmen. Kirchenbücher liegen meist im Archiv der Region, zu der der Ort gehörte.`,
    sitesHeading: "Genealogie-Seiten",
    privacy: "Der Link enthält nur Name, Jahre und Ort der Person und öffnet sich im Browser.",
    sites: {
      familysearch: { name: "FamilySearch", about: "indexierte Kirchenbücher und Volkszählungen weltweit, kostenlos mit Registrierung" },
      "familysearch-sk": { name: "Slowakische Kirchenbücher", about: "digitalisierte slowakische Kirchenbücher bei FamilySearch" },
      myheritage: { name: "MyHeritage", about: "Stammbäume anderer Nutzer, ein Teil der Datensätze ist kostenpflichtig" },
      geni: { name: "Geni", about: "ein gemeinsamer Weltstammbaum" },
      kdejsme: { name: "Kde jsme", about: "wo in Tschechien heute Menschen mit diesem Familiennamen leben" },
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
    noPlace: "Nie wpisano miejsca urodzenia, ślubu ani zgonu, więc nie da się ustalić archiwum. Możesz szukać w serwisach poniżej.",
    unknownPlace: (place: string) =>
      `Miejscowości „${place}” nie ma w wykazie gmin Czech i Słowacji, więc nie da się ustalić archiwum. Księgi zwykle przechowuje archiwum regionu, do którego należała.`,
    sitesHeading: "Serwisy genealogiczne",
    privacy: "Link zawiera tylko imię, lata i miejsce szukanej osoby i otwiera się w przeglądarce.",
    sites: {
      familysearch: { name: "FamilySearch", about: "zindeksowane księgi i spisy z całego świata, bezpłatnie po rejestracji" },
      "familysearch-sk": { name: "Księgi Słowacji", about: "zdigitalizowane słowackie księgi metrykalne w FamilySearch" },
      myheritage: { name: "MyHeritage", about: "drzewa innych użytkowników, część rekordów jest płatna" },
      geni: { name: "Geni", about: "wspólne drzewo genealogiczne całego świata" },
      kdejsme: { name: "Kde jsme", about: "gdzie w Czechach żyją dziś osoby o tym nazwisku" },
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
    noPlace: "Aucun lieu de naissance, de mariage ou de décès n'est renseigné : impossible de déterminer les archives. Vous pouvez chercher sur les sites ci-dessous.",
    unknownPlace: (place: string) =>
      `« ${place} » ne figure pas dans la liste des communes tchèques et slovaques : impossible de déterminer les archives. Les registres sont en général conservés aux archives de la région dont dépendait le lieu.`,
    sitesHeading: "Sites de généalogie",
    privacy: "Le lien ne contient que le nom, les années et le lieu de la personne et s'ouvre dans le navigateur.",
    sites: {
      familysearch: { name: "FamilySearch", about: "registres et recensements indexés du monde entier, gratuit avec inscription" },
      "familysearch-sk": { name: "Registres slovaques", about: "registres paroissiaux slovaques numérisés sur FamilySearch" },
      myheritage: { name: "MyHeritage", about: "arbres d'autres utilisateurs, une partie des actes est payante" },
      geni: { name: "Geni", about: "un arbre généalogique mondial partagé" },
      kdejsme: { name: "Kde jsme", about: "où vivent aujourd'hui en Tchéquie les porteurs de ce nom" },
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
    noPlace: "Nenhum local de nascimento, casamento ou óbito está preenchido, por isso não é possível determinar o arquivo. Pode pesquisar nos sites abaixo.",
    unknownPlace: (place: string) =>
      `“${place}” não consta da lista de localidades da Chéquia e da Eslováquia, por isso não é possível determinar o arquivo. Os registos costumam estar no arquivo da região a que o local pertencia.`,
    sitesHeading: "Sites de genealogia",
    privacy: "A ligação contém apenas o nome, os anos e o local da pessoa e abre no navegador.",
    sites: {
      familysearch: { name: "FamilySearch", about: "registos paroquiais e censos indexados de todo o mundo, grátis com registo" },
      "familysearch-sk": { name: "Registos eslovacos", about: "registos paroquiais eslovacos digitalizados no FamilySearch" },
      myheritage: { name: "MyHeritage", about: "árvores de outros utilizadores; parte dos registos é paga" },
      geni: { name: "Geni", about: "uma árvore genealógica mundial partilhada" },
      kdejsme: { name: "Kde jsme", about: "onde vivem hoje na Chéquia pessoas com este apelido" },
    },
  },
});
