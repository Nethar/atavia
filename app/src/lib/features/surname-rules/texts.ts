// Texty oddílu „Příjmení nových příbuzných“ v okně Nastavení.
import { localized } from "$lib/i18n";

export const tx = localized({
  cs: {
    title: "Příjmení nových příbuzných",
    hint: "Co se předvyplní do formuláře, když na kartě osoby přidáte příbuzného. Předvyplněné příjmení můžete vždy přepsat.",
    parents: "Novému otci a matce vyplnit příjmení rodiny (u matky Novák → Nováková)",
    children: "Novým dětem a sourozencům vyplnit příjmení po otci",
    partner: "Novému partnerovi vyplnit příjmení osoby (manželce příjmení po muži)",
    genderForms: "Převádět příjmení na ženský tvar, Novák → Nováková, Kowalski → Kowalska (vypněte pro rodiny z jiných zemí)",
  },
  sk: {
    title: "Priezviská nových príbuzných",
    hint: "Čo sa predvyplní do formulára, keď na karte osoby pridáte príbuzného. Predvyplnené priezvisko môžete vždy prepísať.",
    parents: "Novému otcovi a matke vyplniť priezvisko rodiny (pri matke Novák → Nováková)",
    children: "Novým deťom a súrodencom vyplniť priezvisko po otcovi",
    partner: "Novému partnerovi vyplniť priezvisko osoby (manželke priezvisko po mužovi)",
    genderForms: "Prevádzať priezvisko na ženský tvar, Novák → Nováková, Kowalski → Kowalska (vypnite pri rodinách z iných krajín)",
  },
  en: {
    title: "Surnames of new relatives",
    hint: "What is pre-filled when you add a relative on a person's card. You can always overwrite the suggested surname.",
    parents: "Fill in the family surname for a new father or mother",
    children: "Fill in the father's surname for new children and siblings",
    partner: "Fill in the person's surname for a new spouse (a wife takes her husband's surname)",
    genderForms: "Use feminine surname forms (Novák → Nováková, Kowalski → Kowalska, as in Czech, Slovak and Polish)",
  },
  de: {
    title: "Nachnamen neuer Verwandter",
    hint: "Was beim Hinzufügen eines Verwandten auf dem Personenblatt vorausgefüllt wird. Der vorgeschlagene Nachname lässt sich jederzeit überschreiben.",
    parents: "Bei neuem Vater oder neuer Mutter den Familiennamen eintragen",
    children: "Bei neuen Kindern und Geschwistern den Nachnamen des Vaters eintragen",
    partner: "Beim neuen Ehepartner den Nachnamen der Person eintragen (die Ehefrau erhält den Namen des Mannes)",
    genderForms: "Weibliche Namensformen verwenden (Novák → Nováková, Kowalski → Kowalska, wie im Tschechischen und Polnischen)",
  },
  pl: {
    title: "Nazwiska nowych krewnych",
    hint: "Co zostanie wstępnie wpisane, gdy dodasz krewnego na karcie osoby. Proponowane nazwisko zawsze można zmienić.",
    parents: "Nowemu ojcu i matce wpisać nazwisko rodowe dziecka",
    children: "Nowym dzieciom i rodzeństwu wpisać nazwisko ojca",
    partner: "Nowemu małżonkowi wpisać nazwisko osoby (żona otrzymuje nazwisko męża)",
    genderForms: "Stosować żeńskie formy nazwisk (Kowalski → Kowalska, Novák → Nováková, jak w polskim i czeskim)",
  },
  fr: {
    title: "Noms des nouveaux parents",
    hint: "Ce qui est prérempli lorsque vous ajoutez un parent depuis la fiche d’une personne. Le nom proposé peut toujours être modifié.",
    parents: "Reprendre le nom de famille pour un nouveau père ou une nouvelle mère",
    children: "Donner le nom du père aux nouveaux enfants et frères et sœurs",
    partner: "Reprendre le nom de la personne pour un nouveau conjoint (l’épouse prend le nom du mari)",
    genderForms: "Utiliser les formes féminines des noms (Novák → Nováková, Kowalski → Kowalska, comme en tchèque et en polonais)",
  },
  pt: {
    title: "Apelidos de novos familiares",
    hint: "O que é preenchido automaticamente ao adicionar um familiar na ficha de uma pessoa. O apelido sugerido pode sempre ser alterado.",
    parents: "Preencher o apelido da família para um novo pai ou mãe",
    children: "Dar o apelido do pai a novos filhos e irmãos",
    partner: "Preencher o apelido da pessoa para um novo cônjuge (a esposa recebe o apelido do marido)",
    genderForms: "Usar formas femininas do apelido (Novák → Nováková, Kowalski → Kowalska, como em checo e polaco)",
  },
});
