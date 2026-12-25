// Texty spojení dvou rodokmenů.
import { localized, pluralCs, pluralPl } from "$lib/i18n";

export const tx = localized({
  cs: {
    menu: "Spojit s jiným rodokmenem…",
    menuTitle: "Připojí osoby, svazky, fotky a soubory z jiného rodokmenu; shodné osoby se spojí",
    title: "Spojit s jiným rodokmenem",
    titleWith: (name: string) => `Spojit s rodokmenem ${name}`,
    /** Filtr v dialogu výběru souboru. */
    fileFilter: "Rodokmeny",
    wrongPassword: "Heslo nesouhlasí.",
    /** Důvod shody, když ji uživatel určil sám. */
    manual: "označeno ručně",
    done: (merged: number, added: number, families: number, media: number, same: number) =>
      `Spojeno: ${merged} ${pluralCs(merged, "shodná osoba", "shodné osoby", "shodných osob")}, ` +
      `${added} ${pluralCs(added, "nová", "nové", "nových")}, ` +
      `${families} ${pluralCs(families, "svazek", "svazky", "svazků")}, ` +
      `${media} ${pluralCs(media, "nový soubor", "nové soubory", "nových souborů")}` +
      (same ? ` (${same} ${pluralCs(same, "stejný se nezdvojil", "stejné se nezdvojily", "stejných se nezdvojilo")})` : "") +
      ". Celé spojení jde vrátit tlačítkem Zpět.",
    intro:
      "Osoby, svazky, fotky a soubory z jiného rodokmenu nebo ze souboru GEDCOM se připojí k tomuto. Shodné osoby program " +
      "rozpozná sám, můžete je ale opravit. Kde se údaje liší, vyberete správný. Druhý rodokmen se nezmění " +
      "a celé spojení jde vrátit tlačítkem Zpět.",
    sameIdent: "Osoby se stejným ID považovat za shodné, když souhlasí aspoň jméno nebo příjmení",
    mediaAsLinks: "U souboru GEDCOM vložit fotky a soubory jen jako odkazy na soubory na disku",
    nothingNew: "V souboru není nic nového, rodokmen se nezměnil.",
    /** Rozbalovací seznam: co se ze souboru GEDCOM nepřevzalo. */
    warnings: (n: number) => `${n} ${pluralCs(n, "upozornění", "upozornění", "upozornění")} k souboru`,
    passwordProtected: "Rodokmen je chráněný heslem:",
    open: "Otevřít",
    summary: (name: string, persons: number, families: number, media: number) =>
      `V rodokmenu ${name} je ${persons} ${pluralCs(persons, "osoba", "osoby", "osob")}, ` +
      `${families} ${pluralCs(families, "svazek", "svazky", "svazků")} a ` +
      `${media} ${pluralCs(media, "fotka nebo soubor", "fotky a soubory", "fotek a souborů")}.`,
    /** Následuje tučné číslo. */
    willMerge: (n: number) => ` ${pluralCs(n, "osoba se spojí se shodnou", "osoby se spojí se shodnými", "osob se spojí se shodnými")}, `,
    willAdd: (n: number) => ` ${pluralCs(n, "přibude", "přibudou", "přibude")}.`,
    tabAll: (n: number) => `Všechny (${n})`,
    tabMatched: (n: number) => `Spojované (${n})`,
    tabSingle: (n: number) => `Samostatné (${n})`,
    search: "Hledat…",
    rematchTitle: "Znovu rozpoznat shodné osoby",
    rematch: "shoda podle ID",
    otherColumn: (name: string) => `Osoba v rodokmenu ${name}`,
    thisColumn: "Shodná osoba v tomto rodokmenu",
    parents: (names: string) => `rodiče ${names}`,
    id: (ident: string) => `ID ${ident}`,
    newPerson: "přibude jako nová osoba",
    notSameTitle: "Nejde o stejnou osobu",
    notSame: "Jiná osoba",
    change: "Změnit…",
    sameAs: "Shodná s…",
    nobody: "Nikdo nevyhovuje.",
    noConflicts: "U shodných osob se žádné údaje neliší. Chybějící údaje se doplní z druhého rodokmenu.",
    conflictsIntro: "Tyto údaje se u shodných osob liší. Vyberte správné; chybějící údaje se doplní samy.",
    allThis: "vše z tohoto",
    allOther: (name: string) => `vše z rodokmenu ${name}`,
    portraitThis: "Portrét v tomto rodokmenu",
    portraitOther: "Portrét v druhém rodokmenu",
    /** Volba hodnoty z tohoto (otevřeného) rodokmenu. */
    thisTree: "tento",
    image: "(obrázek)",
    otherTree: "Jiný rodokmen",
    backToPersons: "← Shodné osoby",
    loading: "Načítám…",
    pick: "Vybrat rodokmen…",
    next: "Pokračovat",
    merging: "Spojuji…",
    merge: "Spojit rodokmeny",
    sameFor: (name: string) => `Shodná osoba pro ${name}`,
    markSame: "Označit jako shodnou",
  },
  sk: {
    menu: "Spojiť s iným rodokmeňom…",
    menuTitle: "Pripojí osoby, zväzky, fotky a súbory z iného rodokmeňa; zhodné osoby sa spoja",
    title: "Spojiť s iným rodokmeňom",
    titleWith: (name: string) => `Spojiť s rodokmeňom ${name}`,
    fileFilter: "Rodokmene",
    wrongPassword: "Heslo nesúhlasí.",
    manual: "označené ručne",
    done: (merged: number, added: number, families: number, media: number, same: number) =>
      `Spojené: ${merged} ${pluralCs(merged, "zhodná osoba", "zhodné osoby", "zhodných osôb")}, ` +
      `${added} ${pluralCs(added, "nová", "nové", "nových")}, ` +
      `${families} ${pluralCs(families, "zväzok", "zväzky", "zväzkov")}, ` +
      `${media} ${pluralCs(media, "nový súbor", "nové súbory", "nových súborov")}` +
      (same ? ` (${same} ${pluralCs(same, "rovnaký sa nezdvojil", "rovnaké sa nezdvojili", "rovnakých sa nezdvojilo")})` : "") +
      ". Celé spojenie sa dá vrátiť tlačidlom Späť.",
    intro:
      "Osoby, zväzky, fotky a súbory z iného rodokmeňa alebo zo súboru GEDCOM sa pripoja k tomuto. Zhodné osoby program " +
      "rozpozná sám, môžete ich však opraviť. Kde sa údaje líšia, vyberiete správny. Druhý rodokmeň sa nezmení " +
      "a celé spojenie sa dá vrátiť tlačidlom Späť.",
    sameIdent: "Osoby s rovnakým ID považovať za zhodné, keď súhlasí aspoň meno alebo priezvisko",
    mediaAsLinks: "Pri súbore GEDCOM vložiť fotky a súbory len ako odkazy na súbory na disku",
    nothingNew: "V súbore nie je nič nové, rodokmeň sa nezmenil.",
    warnings: (n: number) => `${n} ${pluralCs(n, "upozornenie", "upozornenia", "upozornení")} k súboru`,
    passwordProtected: "Rodokmeň je chránený heslom:",
    open: "Otvoriť",
    summary: (name: string, persons: number, families: number, media: number) =>
      `V rodokmeni ${name} je ${persons} ${pluralCs(persons, "osoba", "osoby", "osôb")}, ` +
      `${families} ${pluralCs(families, "zväzok", "zväzky", "zväzkov")} a ` +
      `${media} ${pluralCs(media, "fotka alebo súbor", "fotky a súbory", "fotiek a súborov")}.`,
    willMerge: (n: number) => ` ${pluralCs(n, "osoba sa spojí so zhodnou", "osoby sa spoja so zhodnými", "osôb sa spojí so zhodnými")}, `,
    willAdd: (n: number) => ` ${pluralCs(n, "pribudne", "pribudnú", "pribudne")}.`,
    tabAll: (n: number) => `Všetky (${n})`,
    tabMatched: (n: number) => `Spájané (${n})`,
    tabSingle: (n: number) => `Samostatné (${n})`,
    search: "Hľadať…",
    rematchTitle: "Znova rozpoznať zhodné osoby",
    rematch: "zhoda podľa ID",
    otherColumn: (name: string) => `Osoba v rodokmeni ${name}`,
    thisColumn: "Zhodná osoba v tomto rodokmeni",
    parents: (names: string) => `rodičia ${names}`,
    id: (ident: string) => `ID ${ident}`,
    newPerson: "pribudne ako nová osoba",
    notSameTitle: "Nejde o tú istú osobu",
    notSame: "Iná osoba",
    change: "Zmeniť…",
    sameAs: "Zhodná s…",
    nobody: "Nikto nevyhovuje.",
    noConflicts: "Pri zhodných osobách sa žiadne údaje nelíšia. Chýbajúce údaje sa doplnia z druhého rodokmeňa.",
    conflictsIntro: "Tieto údaje sa pri zhodných osobách líšia. Vyberte správne; chýbajúce údaje sa doplnia samy.",
    allThis: "všetko z tohto",
    allOther: (name: string) => `všetko z rodokmeňa ${name}`,
    portraitThis: "Portrét v tomto rodokmeni",
    portraitOther: "Portrét v druhom rodokmeni",
    thisTree: "tento",
    image: "(obrázok)",
    otherTree: "Iný rodokmeň",
    backToPersons: "← Zhodné osoby",
    loading: "Načítavam…",
    pick: "Vybrať rodokmeň…",
    next: "Pokračovať",
    merging: "Spájam…",
    merge: "Spojiť rodokmene",
    sameFor: (name: string) => `Zhodná osoba pre ${name}`,
    markSame: "Označiť ako zhodnú",
  },
  en: {
    menu: "Merge with another family tree…",
    menuTitle: "Adds people, unions, photos and files from another family tree; matching people are merged",
    title: "Merge with another family tree",
    titleWith: (name: string) => `Merge with family tree ${name}`,
    fileFilter: "Family trees",
    wrongPassword: "Incorrect password.",
    manual: "matched by hand",
    done: (merged: number, added: number, families: number, media: number, same: number) =>
      `Merged: ${merged} matching ${merged === 1 ? "person" : "people"}, ` +
      `${added} new, ` +
      `${families} ${families === 1 ? "union" : "unions"}, ` +
      `${media} new ${media === 1 ? "file" : "files"}` +
      (same ? ` (${same} identical ${same === 1 ? "file was" : "files were"} not duplicated)` : "") +
      ". You can undo the whole merge with Undo.",
    intro:
      "People, unions, photos and files from another family tree or a GEDCOM file are added to this one. The program " +
      "finds matching people itself, but you can correct the matches. Where details differ, you choose the right one. " +
      "The other family tree is not changed and you can undo the whole merge with Undo.",
    sameIdent: "Treat people with the same ID as matching if at least the given name or surname agrees",
    mediaAsLinks: "For a GEDCOM file, add photos and files only as links to files on disk",
    nothingNew: "The file contains nothing new, the family tree has not changed.",
    warnings: (n: number) => `${n} ${n === 1 ? "note" : "notes"} about the file`,
    passwordProtected: "The family tree is password-protected:",
    open: "Open",
    summary: (name: string, persons: number, families: number, media: number) =>
      `Family tree ${name} contains ${persons} ${persons === 1 ? "person" : "people"}, ` +
      `${families} ${families === 1 ? "union" : "unions"} and ` +
      `${media} ${media === 1 ? "photo or file" : "photos and files"}.`,
    willMerge: (n: number) => ` ${n === 1 ? "person will be merged with a match" : "people will be merged with their matches"}, `,
    willAdd: (_n: number) => " will be added.",
    tabAll: (n: number) => `All (${n})`,
    tabMatched: (n: number) => `Matched (${n})`,
    tabSingle: (n: number) => `Unmatched (${n})`,
    search: "Search…",
    rematchTitle: "Find matching people again",
    rematch: "match by ID",
    otherColumn: (name: string) => `Person in family tree ${name}`,
    thisColumn: "Matching person in this family tree",
    parents: (names: string) => `parents ${names}`,
    id: (ident: string) => `ID ${ident}`,
    newPerson: "will be added as a new person",
    notSameTitle: "Not the same person",
    notSame: "Different person",
    change: "Change…",
    sameAs: "Same as…",
    nobody: "No one matches.",
    noConflicts: "No details differ between the matching people. Missing details will be filled in from the other family tree.",
    conflictsIntro: "These details differ between the matching people. Choose the correct ones; missing details are filled in automatically.",
    allThis: "all from this one",
    allOther: (name: string) => `all from ${name}`,
    portraitThis: "Portrait in this family tree",
    portraitOther: "Portrait in the other family tree",
    thisTree: "this one",
    image: "(image)",
    otherTree: "Other family tree",
    backToPersons: "← Matching people",
    loading: "Loading…",
    pick: "Choose family tree…",
    next: "Continue",
    merging: "Merging…",
    merge: "Merge family trees",
    sameFor: (name: string) => `Matching person for ${name}`,
    markSame: "Mark as matching",
  },
  de: {
    menu: "Mit anderem Stammbaum zusammenführen…",
    menuTitle: "Übernimmt Personen, Verbindungen, Fotos und Dateien aus einem anderen Stammbaum; gleiche Personen werden zusammengeführt",
    title: "Mit anderem Stammbaum zusammenführen",
    titleWith: (name) => `Mit dem Stammbaum ${name} zusammenführen`,
    fileFilter: "Stammbäume",
    wrongPassword: "Das Passwort stimmt nicht.",
    manual: "von Hand zugeordnet",
    done: (merged, added, families, media, same) =>
      `Zusammengeführt: ${merged} gleiche ${merged === 1 ? "Person" : "Personen"}, ${added} neu, ` +
      `${families} ${families === 1 ? "Verbindung" : "Verbindungen"}, ${media} neue ${media === 1 ? "Datei" : "Dateien"}` +
      (same ? ` (${same} gleiche nicht doppelt übernommen)` : "") +
      ". Die ganze Zusammenführung lässt sich mit „Rückgängig“ zurücknehmen.",
    intro:
      "Personen, Verbindungen, Fotos und Dateien aus einem anderen Stammbaum oder einer GEDCOM-Datei werden in diesen übernommen. Gleiche Personen erkennt " +
      "das Programm selbst, Sie können die Zuordnung aber korrigieren. Wo sich Angaben unterscheiden, wählen Sie die richtige. Der andere Stammbaum " +
      "bleibt unverändert, und die ganze Zusammenführung lässt sich mit „Rückgängig“ zurücknehmen.",
    sameIdent: "Personen mit gleicher ID als gleich ansehen, wenn mindestens Vor- oder Nachname übereinstimmt",
    mediaAsLinks: "Bei einer GEDCOM-Datei Fotos und Dateien nur als Verweise auf Dateien auf der Festplatte übernehmen",
    nothingNew: "Die Datei enthält nichts Neues, der Stammbaum ist unverändert.",
    warnings: (n: number) => `${n} ${n === 1 ? "Hinweis" : "Hinweise"} zur Datei`,
    passwordProtected: "Der Stammbaum ist durch ein Passwort geschützt:",
    open: "Öffnen",
    summary: (name, persons, families, media) =>
      `Der Stammbaum ${name} enthält ${persons} ${persons === 1 ? "Person" : "Personen"}, ` +
      `${families} ${families === 1 ? "Verbindung" : "Verbindungen"} und ${media} Fotos und Dateien.`,
    willMerge: (n) => ` ${n === 1 ? "Person wird" : "Personen werden"} mit gleichen zusammengeführt, `,
    willAdd: (n) => ` ${n === 1 ? "kommt" : "kommen"} neu hinzu.`,
    tabAll: (n) => `Alle (${n})`,
    tabMatched: (n) => `Zusammengeführt (${n})`,
    tabSingle: (n) => `Eigenständig (${n})`,
    search: "Suchen…",
    rematchTitle: "Gleiche Personen neu erkennen",
    rematch: "Zuordnung nach ID",
    otherColumn: (name) => `Person im Stammbaum ${name}`,
    thisColumn: "Gleiche Person in diesem Stammbaum",
    parents: (names) => `Eltern ${names}`,
    id: (ident) => `ID ${ident}`,
    newPerson: "kommt als neue Person hinzu",
    notSameTitle: "Es ist nicht dieselbe Person",
    notSame: "Andere Person",
    change: "Ändern…",
    sameAs: "Gleich mit…",
    nobody: "Niemand passt.",
    noConflicts: "Bei den gleichen Personen unterscheiden sich keine Angaben. Fehlende Angaben werden aus dem anderen Stammbaum ergänzt.",
    conflictsIntro: "Diese Angaben unterscheiden sich bei gleichen Personen. Wählen Sie die richtigen; fehlende Angaben werden automatisch ergänzt.",
    allThis: "alles aus diesem",
    allOther: (name) => `alles aus dem Stammbaum ${name}`,
    portraitThis: "Porträt in diesem Stammbaum",
    portraitOther: "Porträt im anderen Stammbaum",
    thisTree: "dieser",
    image: "(Bild)",
    otherTree: "Anderer Stammbaum",
    backToPersons: "← Gleiche Personen",
    loading: "Wird geladen…",
    pick: "Stammbaum wählen…",
    next: "Weiter",
    merging: "Wird zusammengeführt…",
    merge: "Stammbäume zusammenführen",
    sameFor: (name) => `Gleiche Person für ${name}`,
    markSame: "Als gleich markieren",
  },
  fr: {
    menu: "Fusionner avec un autre arbre…",
    menuTitle: "Ajoute les personnes, unions, photos et fichiers d’un autre arbre ; les personnes identiques sont fusionnées",
    title: "Fusionner avec un autre arbre",
    titleWith: (name) => `Fusionner avec l’arbre ${name}`,
    fileFilter: "Arbres généalogiques",
    wrongPassword: "Le mot de passe ne correspond pas.",
    manual: "associée manuellement",
    done: (merged, added, families, media, same) =>
      `Fusion terminée : ${merged} ${merged > 1 ? "personnes identiques" : "personne identique"}, ` +
      `${added} ${added > 1 ? "nouvelles" : "nouvelle"}, ${families} ${families > 1 ? "unions" : "union"}, ` +
      `${media} ${media > 1 ? "nouveaux fichiers" : "nouveau fichier"}` +
      (same ? ` (${same} en double non repris)` : "") +
      ". Toute la fusion peut être annulée avec le bouton Annuler.",
    intro:
      "Les personnes, unions, photos et fichiers d’un autre arbre ou d’un fichier GEDCOM sont ajoutés à celui-ci. Le programme reconnaît lui-même " +
      "les personnes identiques, mais vous pouvez corriger. Là où les informations diffèrent, vous choisissez la bonne. L’autre arbre " +
      "n’est pas modifié et toute la fusion peut être annulée avec le bouton Annuler.",
    sameIdent: "Considérer comme identiques les personnes de même numéro si au moins le prénom ou le nom concorde",
    mediaAsLinks: "Pour un fichier GEDCOM, ajouter photos et fichiers seulement comme liens vers les fichiers du disque",
    nothingNew: "Le fichier ne contient rien de nouveau, l’arbre n’a pas changé.",
    warnings: (n: number) => `${n} ${n < 2 ? "remarque" : "remarques"} sur le fichier`,
    passwordProtected: "L’arbre est protégé par un mot de passe :",
    open: "Ouvrir",
    summary: (name, persons, families, media) =>
      `L’arbre ${name} contient ${persons} ${persons > 1 ? "personnes" : "personne"}, ` +
      `${families} ${families > 1 ? "unions" : "union"} et ${media} photos et fichiers.`,
    willMerge: (n) => ` ${n > 1 ? "personnes seront fusionnées" : "personne sera fusionnée"} avec leur double, `,
    willAdd: (n) => ` ${n > 1 ? "seront ajoutées" : "sera ajoutée"}.`,
    tabAll: (n) => `Toutes (${n})`,
    tabMatched: (n) => `Fusionnées (${n})`,
    tabSingle: (n) => `Seules (${n})`,
    search: "Rechercher…",
    rematchTitle: "Reconnaître à nouveau les personnes identiques",
    rematch: "correspondance par numéro",
    otherColumn: (name) => `Personne dans l’arbre ${name}`,
    thisColumn: "Personne identique dans cet arbre",
    parents: (names) => `parents ${names}`,
    id: (ident) => `N° ${ident}`,
    newPerson: "sera ajoutée comme nouvelle personne",
    notSameTitle: "Ce n’est pas la même personne",
    notSame: "Autre personne",
    change: "Modifier…",
    sameAs: "Identique à…",
    nobody: "Aucune personne ne correspond.",
    noConflicts: "Aucune information ne diffère entre les personnes identiques. Les informations manquantes seront complétées à partir de l’autre arbre.",
    conflictsIntro: "Ces informations diffèrent entre les personnes identiques. Choisissez les bonnes ; les informations manquantes seront complétées automatiquement.",
    allThis: "tout de cet arbre",
    allOther: (name) => `tout de l’arbre ${name}`,
    portraitThis: "Portrait dans cet arbre",
    portraitOther: "Portrait dans l’autre arbre",
    thisTree: "cet arbre",
    image: "(image)",
    otherTree: "Autre arbre",
    backToPersons: "← Personnes identiques",
    loading: "Chargement…",
    pick: "Choisir l’arbre…",
    next: "Continuer",
    merging: "Fusion…",
    merge: "Fusionner les arbres",
    sameFor: (name) => `Personne identique à ${name}`,
    markSame: "Marquer comme identique",
  },
  pl: {
    menu: "Scal z innym drzewem…",
    menuTitle: "Dołącza osoby, związki, zdjęcia i pliki z innego drzewa; te same osoby zostaną scalone",
    title: "Scal z innym drzewem",
    titleWith: (name) => `Scal z drzewem ${name}`,
    fileFilter: "Drzewa genealogiczne",
    wrongPassword: "Nieprawidłowe hasło.",
    manual: "oznaczono ręcznie",
    done: (merged, added, families, media, same) =>
      `Scalono: ${merged} ${pluralPl(merged, "ta sama osoba", "te same osoby", "tych samych osób")}, ` +
      `${added} ${pluralPl(added, "nowa", "nowe", "nowych")}, ` +
      `${families} ${pluralPl(families, "związek", "związki", "związków")}, ` +
      `${media} ${pluralPl(media, "nowy plik", "nowe pliki", "nowych plików")}` +
      (same ? ` (${same} ${pluralPl(same, "identyczny nie został zdublowany", "identyczne nie zostały zdublowane", "identycznych nie zostało zdublowanych")})` : "") +
      ". Całe scalenie można cofnąć przyciskiem Cofnij.",
    intro:
      "Osoby, związki, zdjęcia i pliki z innego drzewa lub z pliku GEDCOM zostaną dołączone do tego. Te same osoby program " +
      "rozpozna sam, ale możesz to poprawić. Tam, gdzie dane się różnią, wybierzesz właściwe. Drugie drzewo się nie zmieni, " +
      "a całe scalenie można cofnąć przyciskiem Cofnij.",
    sameIdent: "Osoby z tym samym ID uznawać za tę samą osobę, jeśli zgadza się przynajmniej imię lub nazwisko",
    mediaAsLinks: "W przypadku pliku GEDCOM dodać zdjęcia i pliki tylko jako odnośniki do plików na dysku",
    nothingNew: "W pliku nie ma nic nowego, drzewo się nie zmieniło.",
    warnings: (n: number) => `${n} ${pluralPl(n, "uwaga", "uwagi", "uwag")} do pliku`,
    passwordProtected: "Drzewo jest chronione hasłem:",
    open: "Otwórz",
    summary: (name, persons, families, media) =>
      `W drzewie ${name} jest ${persons} ${pluralPl(persons, "osoba", "osoby", "osób")}, ` +
      `${families} ${pluralPl(families, "związek", "związki", "związków")} i ` +
      `${media} ${pluralPl(media, "zdjęcie lub plik", "zdjęcia i pliki", "zdjęć i plików")}.`,
    willMerge: (n) => ` ${pluralPl(n, "osoba zostanie scalona z tą samą", "osoby zostaną scalone z tymi samymi", "osób zostanie scalonych z tymi samymi")}, `,
    willAdd: (n) => ` ${pluralPl(n, "przybędzie", "przybędą", "przybędzie")}.`,
    tabAll: (n) => `Wszystkie (${n})`,
    tabMatched: (n) => `Scalane (${n})`,
    tabSingle: (n) => `Osobne (${n})`,
    search: "Szukaj…",
    rematchTitle: "Ponownie rozpoznaj te same osoby",
    rematch: "zgodność według ID",
    otherColumn: (name) => `Osoba w drzewie ${name}`,
    thisColumn: "Ta sama osoba w tym drzewie",
    parents: (names) => `rodzice ${names}`,
    id: (ident) => `ID ${ident}`,
    newPerson: "przybędzie jako nowa osoba",
    notSameTitle: "To nie jest ta sama osoba",
    notSame: "Inna osoba",
    change: "Zmień…",
    sameAs: "Ta sama co…",
    nobody: "Nikt nie pasuje.",
    noConflicts: "U tych samych osób żadne dane się nie różnią. Brakujące dane zostaną uzupełnione z drugiego drzewa.",
    conflictsIntro: "Te dane różnią się u tych samych osób. Wybierz właściwe; brakujące dane uzupełnią się same.",
    allThis: "wszystko z tego",
    allOther: (name) => `wszystko z drzewa ${name}`,
    portraitThis: "Portret w tym drzewie",
    portraitOther: "Portret w drugim drzewie",
    thisTree: "to",
    image: "(obraz)",
    otherTree: "Inne drzewo",
    backToPersons: "← Te same osoby",
    loading: "Wczytywanie…",
    pick: "Wybierz drzewo…",
    next: "Dalej",
    merging: "Scalanie…",
    merge: "Scal drzewa",
    sameFor: (name) => `Ta sama osoba co ${name}`,
    markSame: "Oznacz jako tę samą",
  },
  pt: {
    menu: "Fundir com outra árvore…",
    menuTitle: "Junta pessoas, uniões, fotografias e ficheiros de outra árvore; as pessoas coincidentes são fundidas",
    title: "Fundir com outra árvore",
    titleWith: (name) => `Fundir com a árvore ${name}`,
    fileFilter: "Árvores genealógicas",
    wrongPassword: "A palavra-passe está incorreta.",
    manual: "marcado manualmente",
    done: (merged, added, families, media, same) =>
      `Fusão concluída: ${merged} ${merged === 1 ? "pessoa coincidente" : "pessoas coincidentes"}, ` +
      `${added} ${added === 1 ? "nova" : "novas"}, ` +
      `${families} ${families === 1 ? "união" : "uniões"}, ` +
      `${media} ${media === 1 ? "ficheiro novo" : "ficheiros novos"}` +
      (same ? ` (${same} ${same === 1 ? "idêntico não foi duplicado" : "idênticos não foram duplicados"})` : "") +
      ". Toda a fusão pode ser anulada com o botão Anular.",
    intro:
      "As pessoas, uniões, fotografias e ficheiros de outra árvore ou de um ficheiro GEDCOM são acrescentados a esta. O programa reconhece " +
      "sozinho as pessoas coincidentes, mas pode corrigi-lo. Onde os dados diferem, escolhe o correto. A outra árvore não é alterada " +
      "e toda a fusão pode ser anulada com o botão Anular.",
    sameIdent: "Considerar coincidentes as pessoas com o mesmo ID, se pelo menos o nome próprio ou o apelido coincidirem",
    mediaAsLinks: "Num ficheiro GEDCOM, juntar fotografias e ficheiros só como ligações a ficheiros no disco",
    nothingNew: "O ficheiro não tem nada de novo, a árvore não mudou.",
    warnings: (n: number) => `${n} ${n === 1 ? "aviso" : "avisos"} sobre o ficheiro`,
    passwordProtected: "A árvore está protegida por palavra-passe:",
    open: "Abrir",
    summary: (name, persons, families, media) =>
      `A árvore ${name} tem ${persons} ${persons === 1 ? "pessoa" : "pessoas"}, ` +
      `${families} ${families === 1 ? "união" : "uniões"} e ` +
      `${media} ${media === 1 ? "fotografia ou ficheiro" : "fotografias e ficheiros"}.`,
    willMerge: (n) => ` ${n === 1 ? "pessoa será fundida com a coincidente" : "pessoas serão fundidas com as coincidentes"}, `,
    willAdd: (n) => ` ${n === 1 ? "será acrescentada" : "serão acrescentadas"}.`,
    tabAll: (n) => `Todas (${n})`,
    tabMatched: (n) => `A fundir (${n})`,
    tabSingle: (n) => `Isoladas (${n})`,
    search: "Procurar…",
    rematchTitle: "Reconhecer de novo as pessoas coincidentes",
    rematch: "coincidência por ID",
    otherColumn: (name) => `Pessoa na árvore ${name}`,
    thisColumn: "Pessoa coincidente nesta árvore",
    parents: (names) => `pais: ${names}`,
    id: (ident) => `ID ${ident}`,
    newPerson: "será acrescentada como nova pessoa",
    notSameTitle: "Não é a mesma pessoa",
    notSame: "Outra pessoa",
    change: "Alterar…",
    sameAs: "Coincide com…",
    nobody: "Ninguém corresponde.",
    noConflicts: "Nas pessoas coincidentes nenhum dado difere. Os dados em falta são completados a partir da outra árvore.",
    conflictsIntro: "Estes dados diferem nas pessoas coincidentes. Escolha os corretos; os dados em falta são completados automaticamente.",
    allThis: "tudo desta",
    allOther: (name) => `tudo da árvore ${name}`,
    portraitThis: "Retrato nesta árvore",
    portraitOther: "Retrato na outra árvore",
    thisTree: "esta",
    image: "(imagem)",
    otherTree: "Outra árvore",
    backToPersons: "← Pessoas coincidentes",
    loading: "A carregar…",
    pick: "Escolher árvore…",
    next: "Continuar",
    merging: "A fundir…",
    merge: "Fundir árvores",
    sameFor: (name) => `Pessoa coincidente com ${name}`,
    markSame: "Marcar como coincidente",
  },
});
