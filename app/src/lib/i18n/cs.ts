// Čeština: zdrojový jazyk rozhraní. Ostatní jazyky (sk.ts, en.ts …) mají stejnou stavbu.
//
// Pokyny pro překladatele: nepřekládejte doslova, ale tak, jak by text zněl v rodopisném
// programu v daném jazyce. Komentáře u klíčů říkají, kde se text zobrazuje a co jsou parametry.
// Texty s parametry jsou funkce; množná čísla a rody si každý jazyk řeší ve své funkci.
import { pluralCs } from "./plural";

export const cs = {
  /** Obecná tlačítka a slova používaná v mnoha oknech. */
  common: {
    /** Štítek jednorázové bubliny s radou. */
    tip: "Tip",
    gotIt: "Rozumím",
    tipLater: "Tuhle nápovědu najdete i pod „?“ vpravo dole.",
    close: "Zavřít",
    /** Ukončí úpravu v panelu (změny se ukládají samy). */
    done: "Hotovo",
    cancel: "Zrušit",
    save: "Uložit",
    add: "Přidat",
    yes: "Ano",
    no: "Ne",
    /** Odkaz u chybové hlášky nahoře v okně. */
    dismiss: "zavřít",
    /** Osoba bez vyplněného jména (v seznamech a kartách). */
    noName: "(bez jména)",
    /** Nadpis skupiny osob bez příjmení v seznamu osob (křestní jméno mít můžou). */
    noSurname: "(bez příjmení)",
    /** Otázka při zavírání okna s neuloženými změnami (Esc, křížek, klik mimo okno). */
    discardQuestion: "Zahodit rozepsané změny?",
    keepEditing: "Pokračovat v úpravách",
    discard: "Zahodit",
    /** Oznámení dole v okně po smazání (s tlačítkem Zpět): „Smazáno: Jan Novák“. */
    deleted: (what: string) => `Smazáno: ${what}`,
  },

  /** Hlavní lišta okna. */
  /** Horní lišta s nabídkami (Soubor, Úpravy, Rodokmen, Kontrola, Přehledy, Tisk a export, Nápověda). */
  menu: {
    file: "Soubor",
    tree: "Rodokmen",
    // nabídka s tím, co v rodokmenu doplnit nebo opravit
    check: "Kontrola",
    // nabídka s mapou, časovou osou, statistikou, výročími a seznamy osob
    views: "Přehledy",
    help: "Nápověda",
    jump: "Najít osobu nebo funkci…",
    jumpTitle: "Najde osobu i funkci programu podle pár písmen",
    zoomIn: "Větší písmo",
    zoomOut: "Menší písmo",
    zoomReset: "Normální velikost písma",
    // nabídka s tiskem stromu, vějířem, knihou rodu, životopisem, formuláři, webem, výstupy pro sociální sítě,
    // GEDCOM a tabulkou: vše, co z rodokmenu vyrobí soubor nebo papír
    create: "Tisk a export",
    // podnabídka v Souboru: větší, menší a normální písmo
    textSize: "Velikost písma",
    printTree: "Tisk stromu…",
    printTreeTitle: "Strom vybrané osoby k tisku nebo do PDF a obrázku",
    fanChart: "Vějířový graf…",
    fanChartTitle: "Předkové vybrané osoby v mezikružích, i jako plakát",
    biography: "Životopis osoby…",
    // nadpisy skupin v nabídkách: Soubor (save), Úpravy (manyPeople), Rodokmen (parts = prameny, místa, fotky …),
    // Kontrola (complete, correct), Tisk a export (paper, relatives, otherPrograms)
    headings: {
      save: "Uložení a záloha",
      manyPeople: "Více osob najednou",
      parts: "Z čeho se skládá",
      complete: "Co doplnit",
      correct: "Co opravit",
      paper: "Na papír a do PDF",
      relatives: "Pro příbuzné a na web",
      otherPrograms: "Pro jiné programy",
    },
    newTree: "Nový rodokmen",
    open: "Otevřít…",
    // podnabídka se seznamem naposledy otevřených souborů
    recent: "Naposledy otevřené",
    close: "Zavřít",
    import: "Importovat",
    export: "Exportovat",
    // dříve tlačítko „O rodokmenu“: název, autor, poznámka a souhrn rodokmenu
    treeInfo: "Údaje o rodokmenu",
    history: "Historie změn…",
    settings: "Nastavení…",
    undo: "Zpět",
    redo: "Znovu",
    // uloží rodokmen do jiného souboru a dál se pracuje s ním
    saveAs: "Uložit jako…",
    // uloží celý rodokmen i do dalšího souboru, dál se pracuje v původním
    saveCopy: "Uložit kopii…",
    // systémová lišta na Macu: nabídka s úpravami textu a kroky Zpět/Znovu
    edit: "Úpravy",
    window: "Okno",
    cut: "Vyjmout",
    copy: "Kopírovat",
    paste: "Vložit",
    selectAll: "Vybrat vše",
    minimize: "Minimalizovat",
    zoom: "Zvětšit",
    services: "Služby",
    hide: "Skrýt Atavia 2",
    hideOthers: "Skrýt ostatní",
    showAll: "Zobrazit vše",
    fullscreen: "Celá obrazovka",
    closeWindow: "Zavřít okno",
    quit: "Ukončit Atavia 2",
    // Soubor › Ukončit (Windows, Linux); na Macu je „Ukončit Atavia 2“ v nabídce programu
    quitShort: "Ukončit",
  },

  toolbar: {
    /** Nový (prázdný) rodokmen. */
    newTree: "Nový",
    open: "Otevřít…",
    // tlačítko v horní liště: zavře otevřený rodokmen
    close: "Zavřít",
    closeTitle: "Zavřít rodokmen a vrátit se na úvodní obrazovku ({{Ctrl+W}})",
    /** Nabídka s importy (GEDCOM, spojení rodokmenů …). */
    importMenu: "Import",
    exportMenu: "Export",
    toolsMenu: "Nástroje",
    /** Bublina tlačítka ↶; parametr je popis kroku, např. „úprava osoby Jan Novák“. */
    undoStep: (step: string) => `Zpět: ${step} ({{Mod+Z}})`,
    undo: "Zpět",
    redoStep: (step: string) => `Znovu: ${step} ({{Redo}})`,
    redo: "Znovu",
    /** Tlačítko: seznam všech kroků úprav s možností vrátit se o více kroků. */
    history: "Historie",
    historyTitle: "Historie změn: návrat o více kroků",
    /** Rychlé přidání osoby bez vazeb (muž / žena). */
    addMan: "+ Muž",
    addManTitle: "Přidat nového muže bez vazeb",
    addWoman: "+ Žena",
    addWomanTitle: "Přidat novou ženu bez vazeb",
    search: "Hledat",
    searchTitle: "Hledat osobu v seznamu ({{Mod+F}})",
    find: "Najít osobu nebo funkci…",
    findTitle: "Najít osobu nebo funkci ({{Mod+K}})",
    /** Procházení naposledy zobrazených osob (jako v prohlížeči). */
    backTitle: "Zpět ({{Alt+←}})",
    forwardTitle: "Vpřed ({{Alt+→}})",
    saved: "✓ Uloženo",
    savedTitle: (path: string) => `Každá změna se hned ukládá do souboru ${path}`,
    /** Tlačítko se stránkou s údaji o rodokmenu. */
    treeInfo: "O rodokmenu",
    importWarnings: "Upozornění při převodu",
    settings: "Nastavení",
    /** Tlačítko pro instalaci nové verze programu. */
    updateTo: (version: string) => `Aktualizovat na ${version}`,
    downloading: "Stahuji…",
    downloadingPercent: (p: number) => `Stahuji… ${p} %`,
    installing: "Instaluji…",
    /** Malý text vpravo nahoře. */
    version: (v: string) => `verze ${v}`,
  },

  /** Hlášky hlavního okna. */
  app: {
    /** Oznámení po Zpět / Znovu; parametr je popis kroku. */
    undone: (step: string) => `Vráceno: ${step}`,
    redone: (step: string) => `Znovu provedeno: ${step}`,
    savedAsView: "Strom je uložený v Moje stromy. Boxy teď můžete přesouvat, barvit a přidávat komentáře.",
    /** Filtry v dialogu pro otevření a uložení souboru. */
    filterTrees: "Rodokmeny",
    filterAll: "Všechny soubory",
    filterAtavia: "Rodokmen Atavia 2",
    /** Popis v okně pro uložení: rodokmen převedený z Ancestry 1 nebo z GEDCOM. */
    saveImportTitle: "Atavia ukládá rodokmeny ve vlastním formátu. Vyberte, kam rodokmen uložit. Původní soubor zůstane beze změny.",
    /** Popis v okně pro uložení nového prázdného rodokmenu. */
    saveNewTitle: "Vyberte, kam nový rodokmen uložit. Další úpravy se pak ukládají samy.",
    saveSplitTitle: "Vyberte, kam uložit nový rodokmen z vybraných osob.",
    /** Navržený název souboru nového rodokmenu. */
    newTreeFile: "Rodokmen",
    passwordProtected: "Rodokmen je chráněný heslem.",
    password: "Heslo",
    openButton: "Otevřít",
    wrongPassword: "Heslo není správné.",
    /** Pruh nad rodokmenem, do jehož souboru nejde zapisovat. */
    readOnly: "Do tohoto souboru nejde zapisovat (je jen pro čtení nebo ve složce bez práva zápisu), úpravy by se neuložily.",
    readOnlySave: "Uložit jinam…",
    /** Pokus o úpravu v rodokmenu jen pro čtení (hláška i nápověda nad zašedlými políčky). */
    readOnlyEdit: "Rodokmen je otevřený jen pro čtení, měnit ho nejde. Chcete-li ho upravovat, uložte si ho jinam.",
    /** Tlačítko u zadání hesla: poškozený soubor se může tvářit jako chráněný heslem. */
    restoreFromBackup: "Obnovit ze zálohy…",
    backupFailed: (detail: string) =>
      `Zálohu rodokmenu se nepodařilo pořídit (${detail}). Rodokmen je uložený, ale bez čerstvé zálohy; zkontrolujte místo na disku.`,
    crashedLast: (name: string) =>
      `Minule se program při otevírání rodokmenu „${name}“ ukončil, proto se tentokrát neotevřel sám. Otevřete ho ručně, nebo obnovte ze zálohy.`,
    newPerson: "Nová osoba",
  },

  /** Seznam osob vlevo. */
  /** Nabídka na pravém tlačítku u osoby (seznam osob, příbuzní na kartě, výsledky hledání). */
  personMenu: {
    openCard: "Otevřít kartu",
    showTree: "Ukázat ve stromu",
    addParent: "Přidat rodiče",
    addPartner: "Přidat partnera",
    addChild: "Přidat dítě",
    delete: "Smazat osobu",
    hasParents: "Osoba už má otce i matku.",
  },
  list: {
    searchPlaceholder: "Hledat osobu…",
    addPerson: "+ Osoba",
    addPersonTitle: "Přidat osobu bez vazeb",
    addMale: "Přidat muže",
    addFemale: "Přidat ženu",
    addPersonSex: "Přidat muže, nebo ženu",
    /** Počet zobrazených osob z celkového počtu, např. „12 z 340 osob“. */
    noMatch: "Nic neodpovídá hledání.",
    clearSearch: "Zrušit hledání",
    count: (shown: number, total: number) => `${shown} z ${total} osob`,
    sortTitle: "Řazení seznamu",
    sortName: "podle příjmení",
    sortBirth: "podle narození",
    sortId: "podle ID",
    sortFilled: "podle vyplnění",
    /** Krátký název řazení na tlačítku nad seznamem („Příjmení ↑“). */
    sortShort: { name: "Příjmení", birth: "Narození", id: "ID", filled: "Vyplnění" },
    /** Pod stejnými jmény v seznamu osob: „otec Jaroslav“. */
    father: (name: string) => `otec ${name}`,
    descending: "Sestupně",
    ascending: "Vzestupně",
    columnsTitle: "Zobrazované údaje",
    birthSurname: "rodné příjmení",
    id: "ID",
    filled: "% vyplněných údajů",
    headings: "Nadpisy příjmení",
    compact: "Kompaktní seznam (osoba na jednom řádku)",
    /** Za jménem vdané ženy, např. „Nováková roz. Dvořáková“. */
    born: "roz.",
    /** Za rodným příjmením, když se ukazuje rodné: „Nováková provd. Dvořáková“. */
    married: "provd.",
    /** Za rodným příjmením muže, který později nosil jiné: „Novák pozd. Dvořák“. */
    later: "pozd.",
    filledTitle: (p: number) => `Vyplněno ${p} % důležitých údajů`,
    /** Popis táhla mezi seznamem a kartou (pro čtečky obrazovky). */
    widthLabel: "Šířka seznamu osob",
  },

  /** Záložky vpravo. */
  tabs: {
    card: "Karta osoby",
    tree: "Strom",
    views: "Zobrazení",
    viewsTitle: "Uložená zobrazení stromů: vlastní rozmístění, komentáře a barvy",
  },

  /** Stránka O rodokmenu. */
  info: {
    tree: "Rodokmen",
    people: "Osoby",
    families: "Rodiny",
    events: "Události",
    media: "Fotky, dokumenty a portréty",
    groups: "Skupiny",
    file: "Soubor",
    saveAs: "Uložit jako…",
    backups: "Zálohy…",
    historyDialog: "Historie změn…",
    fromGedcom: "Načteno z GEDCOM",
    fromLegacy: "Převod ze staré verze",
    /** „Formát GEDCOM 5.5.1, vytvořil program Gramps 5.2.“ */
    formatGedcom: (format: string, by: string | null) => `Formát ${format}${by ? `, vytvořil program ${by}` : ""}.`,
    /** „Formát rodz, uloženo verzí 1.0.21.“ (verze Ancestry 1) */
    formatLegacy: (format: string, by: string | null) => `Formát ${format}${by ? `, uloženo verzí ${by}` : ""}.`,
    warnings: (n: number) => `Upozornění (${n})`,
    noWarnings: "Vše proběhlo bez upozornění.",
    noPeople: "Rodokmen zatím neobsahuje žádné osoby.",
    addFirst: "Přidat první osobu",
  },

  /** Úvodní obrazovka bez otevřeného rodokmenu. */
  start: {
    opening: "Otevírá se rodokmen…",
    newTree: "Nový rodokmen",
    intro: "Otevřete rodokmen. Program otevře i rodokmeny ze starších verzí (.ancestry, .rodz, .rodx, .rod).",
    openTree: "Otevřít rodokmen…",
    recent: "Naposledy otevřené",
    forget: "Odebrat ze seznamu",
    openLast: "Po spuštění otevřít poslední rodokmen",
  },

  /** Okno Nastavení. */
  settings: {
    title: "Nastavení",
    language: "Jazyk",
    languageHint: "Jazyk oken a nabídek programu. Údaje v rodokmenu se nepřekládají.",
    snippetsTitle: "Vlastní texty na klávesách",
    snippetsHint: "Stiskem klávesy se text vloží do pole, ve kterém právě píšete. Hodí se pro často opakované údaje, třeba název farnosti nebo matriky.",
    notFilled: "nevyplněno",
    /** Záložky okna Nastavení. */
    groupsLabel: "Oddíly nastavení",
    groups: { look: "Vzhled", names: "Jména a příjmení", cardTree: "Karta osoby", checks: "Kontroly", other: "Ostatní" },
  },

  /** Karta osoby (pravá část okna). */
  // otázka „komu se změna týká“ (rodiče jen jedné osobě, nebo i sourozencům …)
  scope: {
    shared: (sibs: string) => `Rodiče jsou společní i se sourozenci: ${sibs}.`,
    removeParentTitle: "Odebrat rodiče",
    addParentTitle: "Přidat rodiče",
    onlyThis: (name: string) => `Jen osobě ${name}`,
    withSiblings: (name: string) => `Osobě ${name} i sourozencům`,
    changePartnerTitle: "Změnit partnera",
    children: (children: string) => `Svazek má děti: ${children}.`,
    newPartnerParent: "Nový partner bude i rodičem dětí",
    newPartnerOnly: "Jen nový svazek, děti zůstanou s dosavadním partnerem",
    removePartnerTitle: "Odebrat partnera",
    removePartnerText: (partner: string, children: string) => `${partner} přestane být i rodičem dětí: ${children}.`,
    removePartnerOk: "Odebrat partnera i jako rodiče",
    removeChildTitle: "Odpojit od rodičů",
    removeChildText: (child: string) => `Od koho odpojit osobu ${child}?`,
    fromBoth: "Od obou rodičů",
    fromOnly: (parent: string) => `Jen od: ${parent}`,
  },
  card: {
    deleteQuestion: (name: string) => `Opravdu smazat osobu ${name}? Krok jde vrátit tlačítkem Zpět.`,
    deleteLockedQuestion: (name: string) => `Osoba ${name} je uzamčená. Přesto ji smazat? Krok jde vrátit tlačítkem Zpět.`,
    deleteTitle: "Smazat osobu",
    /** Tlačítko v potvrzení mazání. */
    deleteOk: "Smazat",
    /** Tlačítko v potvrzení mazání: osobu nemazat. */
    keep: "Ponechat",
    /** Druh dalšího jména osoby, píše se před jméno: „rozená Dvořáková“. */
    bornMale: "rozený",
    bornFemale: "rozená",
    marriedName: "po sňatku",
    nickname: "přezdívka",
    otherName: "jméno",
    /** Štítek u hlavní z více událostí stejného druhu (např. hlavní bydliště). */
    primary: "hlavní",
    addFather: "Přidat otce",
    addMother: "Přidat matku",
    /** Popisek pod osobou na kartě. */
    father: "otec",
    mother: "matka",
    unlinkFather: "Odpojit otce (osoba zůstane v rodokmenu)",
    unlinkMother: "Odpojit matku (osoba zůstane v rodokmenu)",
    siblings: "Sourozenci",
    unlinkSibling: "Odpojit sourozence z rodiny",
    /** Sourozenci se společným jen jedním rodičem. */
    halfSiblingsPaternal: "Nevlastní sourozenci po otci",
    halfSiblingsMaternal: "Nevlastní sourozenci po matce",
    addSibling: "Přidat sourozence",
    addHalfPaternal: "+ Nevlastní po otci",
    addHalfPaternalTitle: "Sourozenec, který má společného jen otce",
    addHalfPaternalDialog: "Přidat nevlastního sourozence po otci",
    addHalfMaternal: "+ Nevlastní po matce",
    addHalfMaternalTitle: "Sourozenec, který má společnou jen matku",
    addHalfMaternalDialog: "Přidat nevlastního sourozence po matce",
    portrait: "Portrét",
    /** Štítek u osoby, která žije. */
    living: "žije",
    /** Štítek u osoby uzamčené proti hromadným úpravám. */
    locked: "uzamčeno",
    lockedTitle: "Osoba je uzamčená. Odemknete ji v úpravách osoby.",
    edit: "Upravit",
    summary: "Shrnutí (text)…",
    summaryTitle: "Shrnutí osoby jako text k uložení nebo tisku",
    personSummary: "Shrnutí osoby",
    kin: "Příbuzní a vztahy",
    more: "Další",
    moreTitle: "Ukázat ve stromu, domovská osoba, sloučení, tisk a export, smazání",
    backToTop: "Zpět nahoru na kartu osoby",
    parentsHeading: "Rodiče a sourozenci",
    kinTitle: "Bratři, tety, bratranci, švagři… a vztah k jiné osobě",
    events: "Události",
    unions: "Partneři a děti",
    /** Malý odkaz u svazku. */
    editUnion: "upravit",
    unionSummary: "shrnutí",
    unionSummaryDialog: "Shrnutí svatby",
    /** Název souboru se shrnutím svatby. */
    unionFile: (a: string, b: string | null) => `${a} a ${b ?? "partner"}`,
    moveUp: "Posunout v pořadí partnerů nahoru",
    moveDown: "Posunout v pořadí partnerů dolů",
    unlinkPartner: "Odpojit partnera (osoba zůstane v rodokmenu)",
    unknownPartner: "Partner neznámý",
    children: (n: number) => (n ? `Děti (${n})` : "Děti"),
    unlinkChild: "Odpojit dítě z rodiny",
    addChildDialog: "Přidat dítě",
    /** Krátké tlačítko mezi dětmi. */
    addChildShort: "+ Dítě",
    addPartner: "Přidat partnera",
    addChild: "Přidat dítě",
    /** Karta, pod svazky: dítě jen této osobě, bez partnera ze svazku. */
    addChildAlone: "Dítě s neznámým partnerem",
    otherDetails: "Další údaje",
    writeEmail: "Napsat e-mail",
    call: "Zavolat",
    openBrowser: "Otevřít v prohlížeči",
    notes: "Poznámky",
    /** Název souboru s poznámkami. */
    notesFile: (name: string) => `${name} – poznámky`,
    /** Záznamy z matrik (citace zápisů). */
    registry: "Matriky",
    registryFile: (name: string) => `${name} – matriky`,
    /** Řádek dole na kartě; „změnit“ je odkaz pro změnu ID. */
    id: (id: string) => `ID ${id}`,
    changeId: "změnit",
    filled: (p: number) => `, vyplněno ${p} % důležitých údajů`,
    created: (date: string) => `Zapsáno ${date}.`,
    changed: (date: string) => `Naposledy změněno ${date}.`,
    editPerson: "Upravit osobu",
    sexLocked: "Pohlaví nejde změnit, osoba má partnera nebo děti. Nejdřív je odeberte.",
    deletePerson: "Smazat osobu",
    changeIdTitle: "Změna identifikátoru",
    idLabel: "Identifikátor (ID)",
    idHint: "Musí být v rodokmenu jedinečný. Prázdné pole vrátí výchozí číslo.",
    fillPartner: "doplnit partnera",
    changePartner: "Změnit partnera",
    changePartnerShort: "změnit partnera",
    changePartnerTitle: "Vyměnit partnera ve svazku; sňatek a děti zůstanou",
    assignChildren: "přiřadit děti",
    assignChildrenTitle: "Přiřadit do svazku děti, které má partner nebo tato osoba z jiného svazku",
    assignChildrenDialog: "Přiřadit děti do svazku",
    assignChildrenHint: "Zaškrtnuté děti budou mít za rodiče oba partnery tohoto svazku. Dítě, které má zapsaného jiného rodiče, se od něj přeřadí.",
    noOtherChildren: "Partneři nemají žádné další děti, které by šlo do svazku přiřadit.",
    otherParent: (name: string) => `rodič ${name}`,
    assignChildrenOk: (n: number) => n ? `Přiřadit (${n})` : "Přiřadit",
    /** Místo otce na kartě, když je otec neznámý (ne jen nevyplněný). */
    fatherUnknown: "otec neznámý",
    addFatherShort: "přidat otce",
    fatherUnknownCancel: "zrušit",
    markFatherUnknown: "otec neznámý",
    fatherUnknownTitle: "Zapsat, že otec je neznámý (třeba u nemanželského dítěte), ne jen nevyplněný",
  },

  /** Formulář osoby a svazku, přidání příbuzného. */
  editor: {
    sex: "Pohlaví",
    male: "muž",
    female: "žena",
    /** Pohlaví neznámé. */
    unknownSex: "neznámé",
    /** Zaškrtávátko: osoba žije. */
    living: "žijící",
    livingDead: "Osoba s vyplněným úmrtím nebo pohřbem, případně narozená před víc lety, než je nejvyšší věk, nežije.",
    /** Zaškrtávátko: osoba je chráněná před hromadnými úpravami. */
    locked: "uzamčeno",
    lockedNote: "Osoba je uzamčená, její údaje nejde měnit. Pro úpravy zrušte zaškrtnutí Uzamčeno.",
    surnameHint: "Současné nebo poslední známé příjmení, u vdané ženy příjmení po sňatku. Rodné příjmení se u ženy píše do řádku „rozená“ pod ním, u muže se přidá přes „Další jméno…“. Neznámé příjmení nechte prázdné.",
    /** Před rodným příjmením ženy pod příjmením (Marie Nováková, rozená Adamová). */
    bornAs: "rozená",
    personPane: "Osoba",
    periodsPane: "Bydliště, vzdělání a povolání",
    /** Druhy jmen osoby. */
    namePrimary: "Jméno",
    nameBirth: "Rodné příjmení",
    nameMarried: "Příjmení po sňatku",
    nameNickname: "Přezdívka",
    removeName: "Odebrat jméno",
    /** Titul před jménem (Ing., MUDr.). */
    prefixTitle: "Titul",
    given: "Jméno",
    surname: "Příjmení",
    /** Titul za jménem (Ph.D., CSc.). */
    suffixTitle: "Titul za",
    addName: "+ Další jméno…",
    events: "Události",
    otherDetails: "Další údaje",
    nameCustom: "Pojmenovat vlastní údaj",
    removeDetail: "Odebrat údaj",
    addDetail: "+ Přidat údaj…",
    customNames: "Názvy vlastních údajů…",
    notes: "Poznámky",
    registry: "Matriky",
    addRegistry: "+ Matriky (volný text)",
    addRegistryTitle: "Volný text o matrikách jako v Ancestry 1. Doporučujeme zapisovat prameny přímo k událostem (+ Pramen).",
    registryPlaceholder: "Odkud údaje pocházejí (matrika, kniha, strana)…",
    eventKind: "Druh události",
    datePlaceholder: "Datum (např. 12.3.1890, okolo 1900)",
    removeEvent: "Odebrat událost",
    expandEvent: "Klik ukáže všechny údaje události",
    collapseEvent: "Sbalit na jeden řádek",
    fillEvent: "doplnit",
    /** Prázdný řádek Úmrtí u osoby se zaškrtnutým „žijící“ (místo „doplnit“). */
    deathLiving: "žije",
    eventSources: (n: number) => `${n} ${pluralCs(n, "pramen", "prameny", "pramenů")}`,
    place: "Místo",
    addEvent: "+ Přidat událost…",
    otherEvent: "Jiná událost…",
    /** Okno úpravy svazku (manželství, partnerství). */
    union: "Svazek",
    unionKind: "Druh svazku",
    /** Záložky při přidávání příbuzného. */
    newPerson: "Nová osoba",
    existingPerson: "Osoba z rodokmenu",
  },

  /** Menší okna hlavní části programu. */
  dialogs: {
    /** Shrnutí osoby nebo svatby jako text. */
    copied: "Zkopírováno ✓",
    copy: "Kopírovat",
    saveFile: "Uložit…",
    print: "Tisknout…",
    /** Výchozí název souboru se shrnutím. */
    summaryFile: "shrnutí",
    textFilter: "Text",
    /** Údaje o rodokmenu (stránka O rodokmenu). */
    treeInfoTitle: "Údaje o rodokmenu",
    edit: "Upravit",
    infoName: "Název",
    infoNamePlaceholder: "např. Rodokmen rodu Novákových",
    infoAuthor: "Autor",
    /** Kdy byl rodokmen založen; volný text. */
    infoCreated: "Vytvořeno",
    infoCreatedPlaceholder: "např. 1998 nebo jaro 2004",
    /** Lidé, kteří s rodokmenem pomáhali. */
    infoCoworkers: "Spolupracovali",
    infoNote: "Další údaje",
    infoEmpty: "Zatím nevyplněno. Můžete doplnit název, autora a další údaje.",
    /** Historie změn. */
    historyTitle: "Historie změn",
    historyHint:
      "Všechny úpravy od otevření rodokmenu (až 500 kroků). Kliknutím na řádek se rodokmen vrátí do stavu po této úpravě. " +
      "Vrácené úpravy zůstanou v seznamu šedě, dokud neprovedete novou změnu, a jde je zase obnovit.",
    /** Navazuje na historyHint; přenosná verze zálohy nedělá, tam se neukáže. */
    historyOlder: "Starší stavy najdete v zálohách.",
    historyStart: "Stav při otevření",
    /** Štítek u aktuálního stavu v historii. */
    historyNow: "teď",
    /** Nadpis oddílu pod kroky Zpět: záznamy z deníku změn v souboru, z dřívějších otevření. */
    historyEarlier: "Dřívější změny (nelze vrátit)",
    historyEarlierHint: "Úpravy z dřívější práce s rodokmenem, posledních 500. Kliknutím na řádek se ukáže karta osoby.",
    historyBack: (n: number) => `Rodokmen je vrácený o ${n} ${pluralCs(n, "krok", "kroky", "kroků")}`,
    historyForward: (n: number) => `Znovu provedeno ${n} ${pluralCs(n, "krok", "kroky", "kroků")}`,
    /** Zálohy. */
    damagedTitle: "Rodokmen je poškozený",
    backupsTitle: "Zálohy rodokmenu",
    damagedText: (file: string) =>
      `Soubor ${file} nejde bezpečně otevřít, je poškozený. Obnovte ho prosím ze zálohy. Poškozený soubor se neztratí, odloží se mezi zálohy.`,
    backupsHint:
      "Program zálohuje rodokmen při každém otevření a během práce každých 15 minut. Drží posledních 10 záloh a k tomu jednu zálohu z každého z posledních 30 dnů.",
    noBackups: "Pro tento rodokmen zatím žádné zálohy nejsou.",
    newest: "(nejnovější)",
    restore: "Obnovit",
    backupPassword: (date: string) => `Záloha z ${date} je chráněná heslem. Zadejte heslo, které rodokmen měl v době zálohy.`,
    wrongBackupPassword: "Heslo k záloze není správné.",
    restoreQuestion: (date: string) =>
      `Obnovit rodokmen do stavu z ${date}? Současný stav se předtím odloží mezi zálohy, takže se k němu můžete vrátit.`,
    openBackupsFolder: "Otevřít složku záloh",
    /** Výběr osoby ze seznamu. */
    goToCard: "Přejít na kartu osoby",
    noMatch: "Nikdo nevyhovuje.",
  },

  /** Okno Příbuzní a vztahy. */
  kin: {
    title: (name: string) => `Příbuzní a vztahy: ${name}`,
    tabKin: "Příbuzní",
    tabRelation: "Vztah k jiné osobě",
    kindLabel: "Druh příbuzných",
    /** Skupiny v seznamu druhů příbuzných. */
    groups: {
      closest: "Nejbližší",
      grand: "Prarodiče a vnoučata",
      wider: "Širší rodina",
      inlaw: "Přes sňatek",
      lines: "Celé linie",
    } as Record<string, string>,
    /** Druhy příbuzných (množné číslo, nadpis seznamu nalezených osob). */
    kinds: {
      parents: "Rodiče",
      partners: "Partneři",
      siblings: "Sourozenci",
      brothers: "Bratři",
      sisters: "Sestry",
      children: "Děti",
      sons: "Synové",
      daughters: "Dcery",
      grandparents: "Dědové a babičky",
      grandfathers: "Dědové",
      grandmothers: "Babičky",
      grandchildren: "Vnukové a vnučky",
      grandsons: "Vnukové",
      granddaughters: "Vnučky",
      uncles_and_aunts: "Strýcové a tety",
      uncles: "Strýcové",
      aunts: "Tety",
      cousins: "Bratranci a sestřenice",
      male_cousins: "Bratranci",
      female_cousins: "Sestřenice",
      nephews_and_nieces: "Synovci a neteře",
      nephews: "Synovci",
      nieces: "Neteře",
      parents_in_law: "Tchán a tchyně",
      sons_in_law: "Zeťové",
      daughters_in_law: "Snachy",
      brothers_in_law: "Švagři",
      sisters_in_law: "Švagrové",
      ancestors: "Všichni předci",
      descendants: "Všichni potomci",
    } as Record<string, string>,
    searching: "Hledám…",
    noneFound: "V rodokmenu nikoho takového nemá.",
    found: (n: number) => `Nalezeno: ${n}. Kliknutím přejdete na kartu.`,
    pickHint: "Vyberte osobu a program pojmenuje vztah a ukáže, přes koho vede.",
    notRelated: "Tyto osoby spolu v rodokmenu nijak spojené nejsou.",
    /** „Jan Novák je“ + název vztahu tučně. */
    is: (name: string) => `${name} je`,
    fromView: (name: string) => `z pohledu osoby ${name}`,
    commonAncestors: "Nejbližší společní předci:",
    path: "Cesta přes rodokmen:",
    saveView: "Uložit jako zobrazení",
    saveViewTitle: "Uloží cestu mezi osobami jako zobrazení k úpravám a tisku",
    /** Komentář v uloženém zobrazení. */
    viewComment: (other: string, rel: string, person: string) => `${other}: ${rel} (z pohledu osoby ${person})`,
    viewName: (a: string, b: string) => `Vztah: ${a} a ${b}`,
  },

  /** Interaktivní strom a jeho tisk. */
  tree: {
    /** Krátké názvy druhů stromu na přepínači. */
    modeFamily: "Rodina",
    modeFamilyTitle: "Rodina: partneři, rodiče obou partnerů a jejich děti",
    modeRelatives: "Příbuzenstvo",
    modeRelativesTitle: "Strom příbuzenstva: předci, sourozenci a potomci",
    /** Předci; odborný název (vývod) zůstává v popisku a nadpisu tisku. */
    modeAncestors: "Předci",
    modeAncestorsTitle: "Rodový vývod: všichni předci",
    modeAgnatic: "Předci po meči",
    modeAgnaticTitle: "Agnátní vývod: jen otcové, mužská linie",
    modeCognatic: "Předci po přeslici",
    modeCognaticTitle: "Kognátní vývod: jen matky, ženská linie",
    /** Potomci; odborný název (rozrod) zůstává v popisku a nadpisu tisku. */
    modeDescendants: "Potomci",
    modeDescendantsTitle: "Rozrod: všichni potomci",
    /** Plné názvy stromů pro nadpis tisku: „Rodový vývod: Jan Novák“. */
    titleRelatives: "Strom příbuzenstva",
    titleFamily: "Rodina",
    titleAncestors: "Rodový vývod",
    titleAgnatic: "Agnátní vývod",
    titleCognatic: "Kognátní vývod",
    titleDescendants: "Rozrod",
    titleWithName: (tree: string, name: string) => `${tree}: ${name}`,
    /** Volba svazku u stromu Rodina: „1. s Marií Novou“ / „2. bez partnera“. */
    unionWith: (i: number, name: string) => `${i}. s ${name}`,
    unionWithout: (i: number) => `${i}. bez partnera`,
    generationsUp: "Generace předků",
    generationsDown: "Generace potomků",
    fewerUp: "O generaci předků méně",
    moreUpGen: "O generaci předků více",
    fewerDown: "O generaci potomků méně",
    moreDownGen: "O generaci potomků více",
    kind: "Druh stromu",
    ancestorsAll: "Všichni předci",
    ancestorsAgnatic: "Po meči (jen otcové)",
    ancestorsCognatic: "Po přeslici (jen matky)",
    generations: "Generace",
    look: "Vzhled",
    lookTitle: "Orientace, spojnice, sourozenci a vzhled boxů",
    zoomReset: "Skutečná velikost",
    moreUp: "+ další generace předků",
    moreDown: "+ další generace potomků",
    /** Počítadlo generací na liště: ukázané z celkem zapsaných („4 z 11“). */
    genOfTotal: (n: number, total: number) => `${n} z ${total}`,
    /** Bublina čísla v počítadle: ukáže všechny generace, další klik vrátí původní počet. */
    genAll: "Zobrazit všechny generace",
    genBack: "Vrátit původní počet generací",
    /** Tlačítko na ploše vedle „+ další generace …“, v závorce počet všech generací. */
    moreAll: (total: number) => `všechny (${total})`,
    help: "Klik osobu označí, tlačítko Strom odsud na ni strom přestaví, dvojklik otevře kartu. Kolečka +/− rozbalí nebo sbalí předky či potomky. Posun tažením, zoom s {{Mod}} a kolečkem.",
    siblings: "Sourozenci",
    partnerBelow: "Partner pod osobou",
    partnerBelowTitle: "Partner každého potomka je pod ním a mezi nimi údaje o svatbě, děti pod partnerem",
    blanks: "Místo i pro neznámé předky",
    blanksTitle: "Pravidelný vývod: každý předek má své místo až do zvoleného počtu generací, neznámí jako prázdný rámeček na vpisování",
    wideFamily: "Širší rodina",
    wideFamilyTitle: "Přidá sourozence a prarodiče obou partnerů, strýce a tety a bratrance a sestřenice",
    otherChildren: "Adoptivní, nevlastní a svěřené děti",
    otherChildrenTitle: "Vypnuto: strom ukáže jen vlastní děti. Vztah dítěte k rodičům se nastavuje na jeho kartě",
    settings: "Nastavení",
    settingsTitle: "Druh stromu, rozložení a vzhled boxů v panelu vedle stromu",
    settingsHeading: "Nastavení stromu",
    sectionLayout: "Rozložení",
    sectionBoxes: "Boxy",
    union: "Svazek",
    orientation: "Orientace stromu",
    vertical: "Na výšku",
    verticalTitle: "Generace pod sebou",
    horizontal: "Na šířku",
    horizontalTitle: "Generace vedle sebe zleva doprava",
    /** Volba směru stromu ve Vzhledu: kam jdou starší generace. */
    direction: "Směr",
    directionTitle: "Kde jsou starší generace",
    olderLeft: "Starší vlevo",
    olderRight: "Starší vpravo",
    olderTop: "Starší nahoře",
    olderBottom: "Starší dole",
    connectors: "Spojnice",
    /** Tvar čar mezi boxy. */
    square: "kolmé",
    slanted: "šikmé",
    /** Nastavení stromu: jak stojí otcova a matčina větev předků (popisek, bublina, dvě možnosti). */
    coupleLines: "Čára mezi partnery",
    coupleLinesTitle: "U šikmých spojnic vede k dítěti čára od každého rodiče. Bez této volby zmizí čára mezi rodiči, zůstane jen tam, kde je u ní popisek svatby.",
    ancestry: "Předci",
    ancestryTitle: "Partneři u sebe: manželé stojí hned vedle sebe, jejich rodiče mohou být stranou. Dítě pod rodiči: dítě je přesně uprostřed pod rodiči, ti jsou ale ve velkém stromu daleko od sebe. Co nejužší: totéž, ale kratší větev se zasune pod sousední.",
    ancestryCouples: "partneři u sebe",
    ancestryCentered: "dítě pod rodiči",
    ancestryCompact: "co nejužší",
    zoomOut: "Zmenšit",
    zoomIn: "Zvětšit",
    centerPerson: "Na osobu",
    fitAll: "Celý strom",
    saveView: "Upravit rozložení",
    saveViewTitle: "Otevře strom jako zobrazení, ve kterém můžete boxy přesouvat, přidávat komentáře a barvy",
    boxStyle: "Vzhled boxů…",
    boxStyleTitle: "Které údaje boxy ukazují, portréty a popisky svateb",
    printExport: "Tisk a export…",
    /** Místní nabídka boxu. */
    openCard: "Otevřít kartu osoby",
    treeFrom: "Strom od této osoby",
    /** Tlačítko u označené osoby ve stromu a vějíři: přestaví strom na ni. */
    treeFromHere: "Strom odsud",
    /** Tlačítko pod hlavní osobou stromu předků: skok na její dítě („↓ Jan Novák ▾“). */
    stepDownChoose: "vybrat dítě",
    stepDownTitle: "O generaci níž: strom bude od tohoto dítěte",
    stepDownOthers: "Vybrat jiné dítě",
    collapseAncestors: "Sbalit předky",
    showAncestors: "Zobrazit předky",
    repeatedAncestor: (n: number) => `Opakovaný předek č. ${n} (ztráta předků): jeho předci jsou u prvního boxu s tímto číslem`,
    firstAncestor: (n: number) => `Předek č. ${n} je ve stromu víckrát (ztráta předků), jeho předci jsou tady`,
    collapseDescendants: "Sbalit potomky",
    showDescendants: "Zobrazit potomky",
    fitWindow: "Celý strom do okna",
    /** Okno tisku a exportu. */
    printTitle: "Tisk a export stromu",
    heading: "Nadpis",
    noHeading: "bez nadpisu",
    /** Výchozí název souboru bez nadpisu. */
    defaultFile: "Strom",
    layout: "Rozložení",
    onePage: "Na jednu stránku",
    tiled: "Na více stránek k slepení",
    poster: "Plakát (jedna velká stránka pro tiskárnu)",
    paper: "Papír",
    paperOrientation: "Orientace",
    byTree: "podle stromu",
    portrait: "na výšku",
    landscape: "na šířku",
    size: "Velikost",
    margin: "Okraj",
    portraits: "Portréty v boxech",
    pages: (n: number, cols: number, rows: number) =>
      `Vyjde ${n} ${pluralCs(n, "stránka", "stránky", "stránek")} (${cols} × ${rows}). Velikost 100 % odpovídá stromu na obrazovce.`,
    posterSize: (w: number, h: number) => `Plakát bude velký ${w} × ${h} mm.`,
    pdfFilter: "Dokument PDF",
    pngDpi: "Rozlišení obrázku PNG",
    pngReduced: (dpi: number) =>
      `Strom je na tento obrázek příliš velký: zmenší se na nejvýš 32 768 bodů, tedy jen asi ${dpi} DPI, a malé písmo bude rozmazané. Uložte ho raději jako PDF nebo SVG, ty zůstanou ostré při jakémkoli zvětšení.`,
    pngResult: (w: string, h: string) => `Obrázek PNG: ${w} × ${h} bodů`,
    pngHint: "Velký strom je na prohlížení lepší jako PDF nebo SVG: SVG otevřete i v prohlížeči webu a zvětšuje se bez rozmazání.",
    // tisk na jednu stránku, když by písmo bylo nečitelně malé
    tooSmallText: (pt: string, paper: string) =>
      `Na jednu stránku ${paper} by písmo vyšlo jen asi ${pt} pt a nedalo by se přečíst. Vytiskněte strom jako plakát (třeba v copy centru), nebo na více stránek k slepení.`,
    switchPoster: "Tisknout jako plakát",
    switchTiled: "Na více stránek k slepení",
    pngLarge: "Soubor může mít desítky MB. Pro běžný tisk stačí 300 DPI.",
    pngFilter: "Obrázek PNG",
    svgFilter: "Vektorový obrázek SVG",
    png: "Obrázek PNG…",
    svg: "SVG…",
    pdf: "Uložit PDF…",
    preparing: "Připravuji…",
    print: "Tisknout…",
  },

  /** Údaje v šabloně boxu stromu, píšou se do složených závorek: {jméno}. Malým písmem,
   *  krátce a bez závorek; v souboru se ukládají česky, v okně se ukazují v jazyce programu. */
  boxTokens: {
    given: "jméno",
    surname: "příjmení",
    birth_surname: "rodné příjmení",
    married_surname: "příjmení po sňatku",
    birth_married: "rodné (po sňatku)",
    married_birth: "po sňatku (rodné)",
    nickname: "přezdívka",
    title_before: "titul před",
    title_after: "titul za",
    years: "roky",
    age: "věk",
    birth: "narození",
    birth_place: "místo narození",
    baptism: "křest",
    baptism_place: "místo křtu",
    death: "úmrtí",
    death_place: "místo úmrtí",
    death_cause: "příčina úmrtí",
    burial: "pohřeb",
    burial_place: "místo pohřbu",
    occupation: "povolání",
    occupation_all: "všechna povolání",
    education: "vzdělání",
    residence: "bydliště",
    ident: "ID",
    wedding: "svatba",
    wedding_place: "místo svatby",
    divorce: "rozvod",
    divorce_place: "místo rozvodu",
  } as Record<string, string>,

  /** Vysvětlení údajů v okně Vzhled boxů (po najetí myší na čip). */
  boxTokenHints: {
    given: "Křestní jméno (i více jmen, např. Jan Karel).",
    surname: "Příjmení. U žen rodné, nebo po sňatku podle volby Nastavení › Vzhled › Jména žen.",
    birth_surname: "Rodné příjmení (u žen za svobodna).",
    married_surname: "Příjmení po sňatku; kdo ho nemá zapsané, má údaj prázdný.",
    birth_married: "Rodné příjmení a v závorce příjmení po sňatku, jen když se liší. Např. Dvořáková (Nováková).",
    married_birth: "Příjmení po sňatku a v závorce rodné, jen když se liší. Např. Nováková (Dvořáková).",
    nickname: "Přezdívka, jak se osobě říkalo.",
    title_before: "Titul před jménem (Ing., MUDr. …).",
    title_after: "Titul za jménem (CSc., Ph.D. …).",
    years: "Roky narození a úmrtí, jen roky. U žijící osoby jen rok narození. Celá data: * {narození} † {úmrtí}.",
    age: "Věk v letech: u zemřelé osoby věk při úmrtí, u žijící dnešní.",
    birth: "Datum narození.",
    birth_place: "Místo narození.",
    baptism: "Datum křtu.",
    baptism_place: "Místo křtu.",
    death: "Datum úmrtí.",
    death_place: "Místo úmrtí.",
    death_cause: "Příčina úmrtí, jak je zapsaná u úmrtí. Např. tuberkulóza.",
    burial: "Datum pohřbu.",
    burial_place: "Místo pohřbu.",
    occupation: "Hlavní povolání (označené ★), jinak první zapsané.",
    occupation_all: "Všechna zapsaná povolání za sebou.",
    education: "Hlavní vzdělání (★), jinak první zapsané.",
    residence: "Hlavní bydliště (★), jinak první zapsané.",
    ident: "Číslo osoby v rodokmenu.",
    wedding: "Datum svatby.",
    wedding_place: "Místo svatby.",
    divorce: "Datum rozvodu (prázdné, pokud rozvod nebyl).",
    divorce_place: "Místo rozvodu.",
  } as Record<string, string>,

  /** Okno Vzhled boxů. */
  boxStyle: {
    width: "Šířka boxů:",
    widthAuto: "podle textu",
    widthNormal: "základní",
    widthWide: "široké",
    scopeDefault: "Toto je výchozí vzhled: platí pro všechny automatické stromy a dostane ho každý nově upravený strom. Stromy už uložené v Moje stromy se nezmění.",
    scopeView: (_name: string) => `Tato změna platí jen pro tento uložený strom. Vpravo vidíte vzhled tohoto stromu a výchozí vzhled, který mají automatické stromy a každý nově uložený strom; tlačítky pod náhledy ho přenesete jedním či druhým směrem.`,
    thisTree: "Vzhled tohoto stromu",
    defaultLook: "Výchozí vzhled",
    makeDefault: "Použít jako výchozí pro všechny stromy",
    makeDefaultTitle: "Vzhled tohoto stromu dostanou automatické stromy a každý nově uložený strom. Stromy už uložené v Moje stromy se nezmění.",
    takeDefault: "Převzít výchozí vzhled",
    takeDefaultTitle: "Tento strom dostane výchozí vzhled (použije se po zavření okna).",
    sameAsDefault: "Tento strom má výchozí vzhled.",
    title: "Vzhled boxů",
    presets: "Hotové šablony:",
    presetNameYears: "Jméno a roky",
    presetNameDates: "Jméno a data",
    presetDates: "Data a místa",
    presetOccupation: "S povoláním",
    presetName: "Jen jméno",
    lines: "Řádky boxu osoby",
    linePlaceholder: "např. * {narození} {místo narození}",
    line: (n: number) => `Řádek ${n}`,
    bold: "tučně",
    boldTitle: "Tučně a větším písmem",
    removeLine: "Odebrat řádek",
    addLine: "+ Řádek",
    customTitle: "Vlastní údaj osoby (Rodokmen › Názvy vlastních údajů)",
    example: (value: string) => `Ukázka: ${value}`,
    tokensHint: "Kliknutím vložíte údaj do vybraného řádku. Řádek, ve kterém není žádný údaj vyplněný, zůstane prázdný. Příjmení se u žen řídí volbou Nastavení › Vzhled › Jména žen; rodné příjmení a příjmení po sňatku jsou pevná. Text před údajem k němu patří: když osoba údaj nemá, nevypíše se ani on (např. ‚† ‘ u žijících). Text se závorkami zůstává.",
    wide: "Široké boxy",
    auto: "Proměnná šířka",
    autoTitle: "Každý box je široký podle svého textu, dlouhá jména se nezkracují",
    portrait: "Portrét:",
    color: "barevně",
    gray: "černobíle",
    /** Portrét: bez portrétu. */
    none: "bez",
    /** Umístění portrétu v boxu: vlevo vedle řádků, nebo nad nimi (užší a vyšší boxy). */
    portraitTop: "nahoře nad jménem",
    // záložky okna Vzhled boxů
    tabs: { content: "Obsah", look: "Vzhled", wedding: "Svatba" },
    /** Vzhled boxů: písmo celého stromu a jeho možnosti v seznamu. */
    font: "Písmo:",
    fontTitle: "Písmo celého stromu, stejné i v tisku a exportu",
    fonts: { default: "Běžné", narrow: "Úzké", serif: "Patkové", classic: "Klasické", typewriter: "Psací stroj", script: "Psací" },
    youngDead: "Děti zemřelé do",
    youngDeadAfter: "let menší a šedě",
    youngDeadTitle: "Ve stromu, v Mých stromech i v tisku mají děti zemřelé v útlém věku menší písmo a šedý rámeček",
    altGen: "Střídat pozadí boxů podle generace",
    altGenTitle: "Boxy každé druhé generace mají jemně odlišné pozadí; barvy jdou změnit vedle (v tmavém vzhledu se ztlumí, aby text zůstal čitelný). Barva boxu nastavená v Upravit rozložení má přednost.",
    altColorRoot: "Barva generace výchozí osoby",
    altColorNext: "Barva další generace",
    altColorsReset: "Výchozí barvy",
    portraitPlace: "Umístění portrétu:",
    portraitLeft: "vlevo vedle jména",
    portraitTopTitle: "Portrét nad jménem: boxy jsou užší a vyšší, strom s mnoha osobami se tolik neroztáhne do šířky",
    wedding: "Popisek svatby u partnerů",
    weddingTitle: "Datum svatby na spojnici partnerů (celé znění popisku je v okně Vzhled boxů)",
    weddingLine: (n: number) => `Popisek svatby, řádek ${n}`,
    preview: "Náhled",
    /** Smyšlená osoba v náhledu. */
    sampleOccupation: "kovář",
    sampleOccupations: "kovář, sedlář",
    sampleEducation: "měšťanská škola",
    default: "Výchozí",
    apply: "Použít",
  },

  /** Uložená zobrazení stromů (záložka Zobrazení). */
  views: {
    newEmpty: "Nový prázdný strom…",
    myTrees: "Moje stromy",
    myTreesTitle: "Ručně upravené stromy: vlastní rozmístění, komentáře a barvy",
    rearrange: "Znovu rozmístit",
    rearrangeTitle: "Seřadí stejné osoby znovu po generacích, aby se nic nepřekrývalo a byly vidět popisky svateb (barvy a komentáře zůstanou)",
    doneTitle: "Hotovo, zpět na automatický strom",
    /** Název ručně upraveného stromu z automatického: „Antonín Dvořák, příbuzenstvo“. */
    autoName: (name: string, kind: string) => `${name}, ${kind.toLocaleLowerCase("cs")}`,
    defaultName: "Zobrazení",
    deleteQuestion: (name: string) => `Smazat zobrazení „${name}“? Osoby v rodokmenu zůstanou beze změny.`,
    deleteTitle: "Smazat zobrazení",
    delete: "Smazat",
    /** Výběr boxů podle druhu. */
    pickAll: "Vše",
    pickNone: "Nic",
    pickInvert: "Obrátit výběr",
    pickPeople: "Všechny osoby",
    pickMen: "Muži",
    pickWomen: "Ženy",
    pickLiving: "Žijící",
    pickDeceased: "Zesnulí",
    pickComments: "Komentáře",
    selected: (n: number) => `Vybráno: ${n}`,
    nothingSuch: "Nic takového v zobrazení není.",
    alreadyIn: "Osoba už v zobrazení je, je vybraná.",
    /** „Další rodiče v rodokmenu nejsou…“ podle druhu příbuzných. */
    noMoreParents: "Další rodiče v rodokmenu nejsou, nebo už jsou v zobrazení.",
    noMorePartners: "Další partneři v rodokmenu nejsou, nebo už jsou v zobrazení.",
    noMoreChildren: "Další děti v rodokmenu nejsou, nebo už jsou v zobrazení.",
    noMoreSiblings: "Další sourozenci v rodokmenu nejsou, nebo už jsou v zobrazení.",
    openCard: "Otevřít kartu osoby",
    addParents: "Přidat rodiče",
    addPartners: "Přidat partnery",
    addChildren: "Přidat děti",
    addSiblings: "Přidat sourozence",
    editComment: "Upravit komentář",
    removeFromView: "Odebrat ze zobrazení",
    addPerson: "Přidat osobu…",
    addComment: "Přidat komentář…",
    selectAll: "Vybrat vše",
    fitWindow: "Celé zobrazení do okna",
    savedViews: "Uložená zobrazení",
    noView: "žádné zobrazení",
    new: "Nové…",
    /** Výchozí název kopie zobrazení. */
    copyName: (name: string) => `${name} (kopie)`,
    copy: "Kopie…",
    rename: "Přejmenovat…",
    zoomOut: "Zmenšit",
    zoomIn: "Zvětšit",
    fitAll: "Celé zobrazení",
    boxStyle: "Vzhled boxů…",
    boxStyleTitle: "Které údaje boxy v tomto zobrazení ukazují, portréty a popisky svateb",
    printExport: "Tisk a export…",
    plusPerson: "+ Osoba…",
    plusComment: "+ Komentář…",
    addToSelected: "Přidat k vybrané osobě:",
    /** Tlačítka za „Přidat k vybrané osobě:“ (4. pád). */
    parents: "rodiče",
    partners: "partnery",
    children: "děti",
    siblings: "sourozence",
    color: "Barva ▾",
    pick: "Vybrat ▾",
    pickTitle: "Vybrat boxy podle druhu",
    remove: "Odebrat",
    removeTitle: "Odebrat ze zobrazení (Delete). Osoba v rodokmenu zůstane.",
    lines: "Čáry",
    linesSquare: "pravoúhlé",
    linesStraight: "přímé",
    line: "Čára ▾",
    lineTitle: "Spojit dva vybrané boxy nebo komentáře vlastní čarou",
    lineStraight: "Rovná",
    lineElbow: "Lomená",
    lineVH: "Dvakrát lomená (svisle)",
    lineHV: "Dvakrát lomená (vodorovně)",
    lineNeedsTwo: "Vyberte dva boxy nebo komentáře, které má čára spojit.",
    linkStart: "Spojit čárou…",
    linkTwo: "Spojit čárou ▾",
    linkHint: "Klikněte na box nebo komentář, se kterým se má spojit (Esc zruší).",
    pickVerb: "Vybrat",
    linesVerb: "Čáry",
    colorBackground: "Pozadí",
    colorBorder: "Rámeček",
    colorText: "Písmo",
    colorLine: "Čára",
    bold: "Tučně",
    italic: "Kurzíva",
    removeLine: "Smazat čáru",
    lineBendTitle: "Táhnutím posunete zlom čáry",
    lineBendResetTitle: "Táhnutím posunete zlom čáry, dvojklikem ho vrátíte doprostřed",
    emptyHint: "Zobrazení je prázdné. Přidejte první osobu, nebo ji přetáhněte ze seznamu vlevo.",
    help:
      "Osobu přidáte přetažením ze seznamu vlevo. Boxy přesunete tažením, Shift+klik nebo Shift+tažení vybere víc boxů, šipky posouvají vybrané. " +
      "Dvojklik otevře kartu osoby nebo upraví komentář. Delete odebere ze zobrazení. Pravé tlačítko na prázdné ploše nabídne výběry a styl čar. Každá změna se hned ukládá a jde vrátit ({{Mod+Z}}).",
    intro: "Uložené zobrazení je strom, který si sami rozmístíte: přesunete boxy, přidáte komentáře, obarvíte větve a pak ho vytisknete.",
    introHint: "Začněte prázdným zobrazením, nebo na záložce Strom použijte „Uložit jako zobrazení…“.",
    newView: "Nové zobrazení…",
    boxStyleDialog: "Vzhled boxů v zobrazení",
    newTitle: "Nové zobrazení",
    copyTitle: "Kopie zobrazení",
    renameTitle: "Přejmenovat zobrazení",
    namePlaceholder: "Název zobrazení",
    renameButton: "Přejmenovat",
    create: "Vytvořit",
    addPersonTitle: "Přidat osobu do zobrazení",
    newComment: "Nový komentář",
    commentPlaceholder: "Text komentáře",
    /** Barvy boxů a komentářů. */
    colors: {
      none: "Bez barvy",
      black: "Černá",
      yellow: "Žlutá",
      orange: "Oranžová",
      red: "Červená",
      purple: "Fialová",
      blue: "Modrá",
      green: "Zelená",
      gray: "Šedá",
    } as Record<string, string>,
  },

  /** Kalendářní názvy a zápis data (výročí, statistika, výpisy). */
  dates: {
    months: ["leden", "únor", "březen", "duben", "květen", "červen", "červenec", "srpen", "září", "říjen", "listopad", "prosinec"],
    /** Den a měsíc dohromady: „17. prosince“. */
    dayMonth: (day: number, month: number) =>
      `${day}. ${["ledna", "února", "března", "dubna", "května", "června", "července", "srpna", "září", "října", "listopadu", "prosince"][month - 1]}`,
    /** Od pondělí. */
    weekdays: ["pondělí", "úterý", "středa", "čtvrtek", "pátek", "sobota", "neděle"],
    /** Krátký číselný zápis: „17. 12. 2026“ a „17. 12.“ */
    numeric: (day: number, month: number, year: number) => `${day}. ${month}. ${year}`,
    numericShort: (day: number, month: number) => `${day}. ${month}.`,
    /** Kdy výročí nastane. */
    today: "dnes",
    tomorrow: "zítra",
    inDays: (n: number) => `za ${n} ${n < 5 ? "dny" : "dní"}`,
  },

  /** Názvy údajů z rodokmenu (stejné v oknech, výpisech i PDF). */
  labels: {
    /** Druhy událostí. */
    events: {
      birth: "Narození",
      baptism: "Křest",
      death: "Úmrtí",
      burial: "Pohřeb",
      marriage: "Sňatek",
      divorce: "Rozvod",
      residence: "Bydliště",
      occupation: "Povolání",
      education: "Vzdělání",
      // další události z GEDCOM
      cremation: "Kremace",
      adoption: "Adopce",
      bar_mitzvah: "Bar micva",
      bat_mitzvah: "Bat micva",
      blessing: "Požehnání",
      adult_christening: "Křest v dospělosti",
      /** Církevní svátost (biřmování), ne konfirmace v obecném smyslu. */
      confirmation: "Biřmování",
      first_communion: "První svaté přijímání",
      /** Kněžské svěcení. */
      ordination: "Svěcení",
      naturalization: "Udělení občanství",
      emigration: "Vystěhování",
      immigration: "Přistěhování",
      census: "Sčítání lidu",
      probate: "Dědické řízení",
      will: "Závěť",
      graduation: "Absolutorium",
      retirement: "Odchod do důchodu",
      military: "Vojenská služba",
      religion: "Vyznání",
      event: "Událost",
      engagement: "Zasnoubení",
      marriage_banns: "Ohlášky",
      marriage_contract: "Svatební smlouva",
      marriage_license: "Povolení k sňatku",
      marriage_settlement: "Předmanželská smlouva",
      annulment: "Prohlášení manželství za neplatné",
      divorce_filed: "Žádost o rozvod",
    } as Record<string, string>,
    /** Doplňující údaje k události; malým písmenem, píše se za název události. */
    details: {
      cause: "příčina",
      /** Volná poznámka k události (odkaz „+ poznámka“). */
      description: "poznámka",
      officiant: "oddávající",
      /** Oddávající u křtu a pohřbu (stejný údaj, jiný název podle události). */
      "officiant.baptism": "křtil",
      "officiant.confirmation": "biřmoval",
      "officiant.burial": "pohřbil",
      /** Porodní bába u narození. */
      midwife: "porodní bába",
      /** Kněz, který zaopatřil umírajícího (u úmrtí). */
      last_rites: "zaopatřil",
      witnesses: "svědci",
      /** Jeden svědek (u sňatku, křtu); „svědci“ výše je starší zápis více jmen v jednom poli. */
      witness: "svědek",
      /** Kmotr nebo kmotra při křtu. */
      godparent: "kmotr",
      source: "pramen",
    } as Record<string, string>,
    attributes: {
      email: "E-mail",
      phone: "Telefon",
      web: "Web",
      religion: "Vyznání",
      nationality: "Národnost",
      citizenship: "Státní občanství",
    } as Record<string, string>,
    /** Vlastní údaj bez pojmenování; parametr je číslo 1–5. */
    customField: (n: string) => `Vlastní údaj ${n}`,
    /** Druh partnerského svazku. */
    unions: {
      partners: "Partneři",
      married: "Manželství",
      divorced: "Rozvedené manželství",
    } as Record<string, string>,
    /** Nadpis rodiny na kartě osoby podle vztahu dítěte k rodičům. U vlastních rodičů
     *  („birth“) se nadpis nezobrazuje, proto je prázdný. */
    relations: {
      birth: "",
      adopted: "Adoptivní rodina",
      step: "Nevlastní rodina",
      foster: "Pěstounská rodina",
    } as Record<string, string>,
  },

  /** Množné číslo „osoba“ (pro funkce, které ho potřebují). */
  people: (n: number) => `${n} ${pluralCs(n, "osoba", "osoby", "osob")}`,
};
