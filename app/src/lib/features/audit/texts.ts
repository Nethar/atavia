// Texty kontroly celého rodokmenu.
import { localized, pluralCs, pluralPl } from "$lib/i18n";

export const tx = localized({
  cs: {
    menu: "Kontrola rodokmenu…",
    menuTitle: "Najde nesmyslná data a časové rozpory v celém rodokmenu",
    title: "Kontrola rodokmenu",
    checking: "Kontroluji…",
    allOk: "✓ V rodokmenu se nenašly žádné rozpory.",
    found: (issues: number, people: number) =>
      `Nalezeno upozornění: ${issues} u ${people} ${pluralCs(people, "osoby", "osob", "osob")}.`,
    kindLabel: "Druh upozornění",
    allKinds: "všechny druhy",
    showCard: "Zobrazit kartu osoby",
    hint:
      "Kontrolují se data událostí, věk při narození dětí a sňatku, úmrtí před narozením, osoby bez jména, " +
      "předci chybně označení jako žijící, osoby se stejným jménem i datem narození a chybné propojení předků. Přibližná data se berou v úvahu.",
    duplicatesHint: "Stejného člověka zapsaného dvakrát, třeba s jinou podobou jména nebo jen přibližným datem, hledá samostatný přehled.",
    livingFound: (n: number) =>
      `${n} ${pluralCs(n, "osoba je označená", "osoby jsou označené", "osob je označených")} jako žijící, ale podle dat už nejspíš ${pluralCs(n, "nežije", "nežijí", "nežije")}.`,
    livingFix: (n: number) => (n === 1 ? "Odškrtnout „žijící“" : `Odškrtnout „žijící“ u všech\u00a0${n}`),
    livingDone: (n: number) => `Odškrtnuto „žijící“ u ${n} ${pluralCs(n, "osoby", "osob", "osob")}`,
    livingLocked: (n: number) => `Uzamčené osoby se nezmění (${n}).`,
  },
  sk: {
    menu: "Kontrola rodokmeňa…",
    menuTitle: "Nájde nezmyselné dátumy a časové rozpory v celom rodokmeni",
    title: "Kontrola rodokmeňa",
    checking: "Kontrolujem…",
    allOk: "✓ V rodokmeni sa nenašli žiadne rozpory.",
    found: (issues, people) => `Nájdené upozornenia: ${issues} pri ${people} ${pluralCs(people, "osobe", "osobách", "osobách")}.`,
    kindLabel: "Druh upozornenia",
    allKinds: "všetky druhy",
    showCard: "Zobraziť kartu osoby",
    hint:
      "Kontrolujú sa dátumy udalostí, vek pri narodení detí a pri sobáši, úmrtie pred narodením, osoby bez mena, " +
      "predkovia omylom označení ako žijúci, osoby s rovnakým menom aj dátumom narodenia a chybné prepojenie predkov. Približné dátumy sa berú do úvahy.",
    duplicatesHint: "Toho istého človeka zapísaného dvakrát, napríklad s inou podobou mena alebo len približným dátumom, hľadá samostatný prehľad.",
    livingFound: (n) =>
      `${n} ${pluralCs(n, "osoba je označená", "osoby sú označené", "osôb je označených")} ako ${pluralCs(n, "žijúca", "žijúce", "žijúce")}, ale podľa údajov už zrejme ${pluralCs(n, "nežije", "nežijú", "nežije")}.`,
    livingFix: (n) => (n === 1 ? "Zrušiť „žijúci“" : `Zrušiť „žijúci“ pri všetkých\u00a0${n}`),
    livingDone: (n) => `Zrušené „žijúci“ pri ${n} ${pluralCs(n, "osobe", "osobách", "osobách")}`,
    livingLocked: (n) => `Uzamknuté osoby sa nezmenia (${n}).`,
  },
  en: {
    menu: "Check the tree…",
    menuTitle: "Finds impossible dates and timeline conflicts across the whole tree",
    title: "Tree check",
    checking: "Checking…",
    allOk: "✓ No problems were found in the tree.",
    found: (issues, people) => `Found ${issues} ${issues === 1 ? "warning" : "warnings"} for ${people} ${people === 1 ? "person" : "people"}.`,
    kindLabel: "Type of warning",
    allKinds: "all types",
    showCard: "Show person",
    hint:
      "Checks event dates, age at the birth of children and at marriage, death before birth, people without a name, " +
      "ancestors marked as living by mistake, people with the same name and birth date and ancestors linked in a loop. Approximate dates are taken into account.",
    duplicatesHint: "A separate overview looks for the same person entered twice, for example with a different form of the name or only an approximate date.",
    livingFound: (n) =>
      `${n} ${n === 1 ? "person is" : "people are"} marked as living, but the data suggest they are no longer alive.`,
    livingFix: (n) => (n === 1 ? "Untick “living”" : `Untick “living” for all\u00a0${n}`),
    livingDone: (n) => `“Living” unticked for ${n} ${n === 1 ? "person" : "people"}`,
    livingLocked: (n) => `Locked people will not be changed (${n}).`,
  },
  de: {
    menu: "Stammbaum prüfen…",
    menuTitle: "Findet unsinnige Daten und zeitliche Widersprüche im ganzen Stammbaum",
    title: "Stammbaumprüfung",
    checking: "Wird geprüft…",
    allOk: "✓ Im Stammbaum wurden keine Widersprüche gefunden.",
    found: (issues, people) => `Gefundene Hinweise: ${issues} bei ${people} ${people === 1 ? "Person" : "Personen"}.`,
    kindLabel: "Art des Hinweises",
    allKinds: "alle Arten",
    showCard: "Personenblatt anzeigen",
    hint:
      "Geprüft werden die Daten der Ereignisse, das Alter bei der Geburt der Kinder und bei der Heirat, Tod vor der Geburt, Personen ohne Namen, " +
      "irrtümlich als lebend markierte Vorfahren, Personen mit gleichem Namen und Geburtsdatum und fehlerhafte Verknüpfungen der Vorfahren. Ungefähre Daten werden berücksichtigt.",
    duplicatesHint: "Doppelt eingetragene Personen, etwa mit einer anderen Namensform oder nur ungefährem Datum, sucht eine eigene Übersicht.",
    livingFound: (n) =>
      `${n} ${n === 1 ? "Person ist" : "Personen sind"} als lebend markiert, ${n === 1 ? "lebt" : "leben"} den Daten nach aber vermutlich nicht mehr.`,
    livingFix: (n) => (n === 1 ? "„Lebend“ entfernen" : `„Lebend“ bei allen\u00a0${n} entfernen`),
    livingDone: (n) => `„Lebend“ bei ${n} ${n === 1 ? "Person" : "Personen"} entfernt`,
    livingLocked: (n) => `Gesperrte Personen werden nicht geändert (${n}).`,
  },
  fr: {
    menu: "Vérifier l’arbre…",
    menuTitle: "Repère les dates incohérentes et les contradictions chronologiques dans tout l’arbre",
    title: "Vérification de l’arbre",
    checking: "Vérification…",
    allOk: "✓ Aucune incohérence n’a été trouvée dans l’arbre.",
    found: (issues, people) => `Avertissements : ${issues} pour ${people} ${people > 1 ? "personnes" : "personne"}.`,
    kindLabel: "Type d’avertissement",
    allKinds: "tous les types",
    showCard: "Afficher la fiche",
    hint:
      "Sont vérifiés : les dates des événements, l’âge à la naissance des enfants et au mariage, un décès avant la naissance, les personnes sans nom, " +
      "les ancêtres indiqués à tort comme vivants, les personnes de mêmes nom et date de naissance et les liens erronés entre ancêtres. Les dates approximatives sont prises en compte.",
    duplicatesHint: "Une même personne saisie deux fois, par exemple avec une autre forme du nom ou une date approximative, se cherche dans un aperçu séparé.",
    livingFound: (n) =>
      `${n} ${n > 1 ? "personnes sont indiquées comme vivantes, mais sont" : "personne est indiquée comme vivante, mais est"} probablement ${n > 1 ? "décédées" : "décédée"} d’après les données.`,
    livingFix: (n) => (n === 1 ? "Décocher « vivant »" : `Décocher « vivant » pour les\u00a0${n}`),
    livingDone: (n) => `« Vivant » décoché pour ${n} ${n > 1 ? "personnes" : "personne"}`,
    livingLocked: (n) => `Les personnes verrouillées ne seront pas modifiées (${n}).`,
  },
  pl: {
    menu: "Sprawdzanie drzewa…",
    menuTitle: "Znajduje nieprawdopodobne daty i sprzeczności w całym drzewie",
    title: "Sprawdzanie drzewa",
    checking: "Sprawdzam…",
    allOk: "✓ W drzewie nie znaleziono żadnych sprzeczności.",
    found: (issues, people) => `Znalezione uwagi: ${issues} u ${people} ${pluralPl(people, "osoby", "osób", "osób")}.`,
    kindLabel: "Rodzaj uwagi",
    allKinds: "wszystkie rodzaje",
    showCard: "Pokaż kartę osoby",
    hint:
      "Sprawdzane są daty zdarzeń, wiek przy narodzinach dzieci i ślubie, zgon przed urodzeniem, osoby bez imienia, " +
      "przodkowie błędnie oznaczeni jako żyjący, osoby o tym samym imieniu, nazwisku i dacie urodzenia i błędne powiązania przodków. Daty przybliżone są brane pod uwagę.",
    duplicatesHint: "Tę samą osobę wpisaną dwa razy, na przykład z inną formą imienia lub tylko przybliżoną datą, wyszukuje osobne zestawienie.",
    livingFound: (n) =>
      `${n} ${pluralPl(n, "osoba jest oznaczona", "osoby są oznaczone", "osób jest oznaczonych")} jako ${pluralPl(n, "żyjąca", "żyjące", "żyjące")}, ale według danych prawdopodobnie już ${pluralPl(n, "nie żyje", "nie żyją", "nie żyje")}.`,
    livingFix: (n) => (n === 1 ? "Odznacz „żyjący”" : `Odznacz „żyjący” u wszystkich\u00a0${n}`),
    livingDone: (n) => `Odznaczono „żyjący” u ${n} ${pluralPl(n, "osoby", "osób", "osób")}`,
    livingLocked: (n) => `Zablokowane osoby nie zostaną zmienione (${n}).`,
  },
  pt: {
    menu: "Verificação da árvore…",
    menuTitle: "Encontra datas impossíveis e incoerências em toda a árvore",
    title: "Verificação da árvore",
    checking: "A verificar…",
    allOk: "✓ Não foram encontradas incoerências na árvore.",
    found: (issues, people) => `Avisos encontrados: ${issues} em ${people} ${people === 1 ? "pessoa" : "pessoas"}.`,
    kindLabel: "Tipo de aviso",
    allKinds: "todos os tipos",
    showCard: "Mostrar a ficha da pessoa",
    hint:
      "São verificadas as datas dos acontecimentos, a idade ao nascimento dos filhos e ao casamento, óbitos antes do nascimento, pessoas sem nome, " +
      "ascendentes marcados por engano como vivos, pessoas com o mesmo nome e data de nascimento e ligações erradas entre ascendentes. As datas aproximadas são tidas em conta.",
    duplicatesHint: "A mesma pessoa registada duas vezes, por exemplo com outra forma do nome ou só com uma data aproximada, procura-se num resumo próprio.",
    livingFound: (n) =>
      `${n} ${n === 1 ? "pessoa está marcada como viva, mas, segundo os dados, provavelmente já faleceu" : "pessoas estão marcadas como vivas, mas, segundo os dados, provavelmente já faleceram"}.`,
    livingFix: (n) => (n === 1 ? "Desmarcar «vivo»" : `Desmarcar «vivo» em todas as\u00a0${n}`),
    livingDone: (n) => `«Vivo» desmarcado em ${n} ${n === 1 ? "pessoa" : "pessoas"}`,
    livingLocked: (n) => `As pessoas bloqueadas não serão alteradas (${n}).`,
  },
});
