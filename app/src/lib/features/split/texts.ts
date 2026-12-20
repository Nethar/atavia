// Texty okna Nový rodokmen z vybraných osob.
import { localized } from "$lib/i18n";

export const tx = localized({
  cs: {
    /** Navržený název souboru. */
    fileName: (name: string) => `${name} – výběr`,
    menu: "Nový rodokmen z vybraných osob…",
    menuTitle: "Oddělit část rodokmenu do nového souboru",
    title: "Nový rodokmen z vybraných osob",
    done: "Nový rodokmen z vybraných osob je uložený a otevřený.",
    /** saved: otevřený rodokmen je uložený v souboru. */
    intro: (saved: boolean) =>
      "Vyberte osoby, které má nový rodokmen obsahovat. Přenesou se s fotkami, dokumenty a skupinami; " +
      `vazby na nevybrané osoby se vynechají. Otevřený rodokmen zůstane beze změny${saved ? " ve svém souboru" : ""}.`,
    create: (n: number) => `Vytvořit nový rodokmen (${n})`,
  },
  sk: {
    fileName: (name: string) => `${name} – výber`,
    menu: "Nový rodokmeň z vybraných osôb…",
    menuTitle: "Oddeliť časť rodokmeňa do nového súboru",
    title: "Nový rodokmeň z vybraných osôb",
    done: "Nový rodokmeň z vybraných osôb je uložený a otvorený.",
    intro: (saved: boolean) =>
      "Vyberte osoby, ktoré má nový rodokmeň obsahovať. Prenesú sa s fotkami, dokumentmi a skupinami; " +
      `väzby na nevybrané osoby sa vynechajú. Otvorený rodokmeň zostane bez zmeny${saved ? " vo svojom súbore" : ""}.`,
    create: (n: number) => `Vytvoriť nový rodokmeň (${n})`,
  },
  en: {
    fileName: (name: string) => `${name} – selection`,
    menu: "New tree from selected people…",
    menuTitle: "Split part of the family tree into a new file",
    title: "New tree from selected people",
    done: "The new family tree from the selected people is saved and open.",
    intro: (saved: boolean) =>
      "Choose the people the new family tree should contain. Their photos, documents and groups come with them; " +
      `links to people you did not choose are left out. The open family tree stays unchanged${saved ? " in its file" : ""}.`,
    create: (n: number) => `Create new tree (${n})`,
  },
  de: {
    fileName: (name: string) => `${name} – Auswahl`,
    menu: "Neuer Stammbaum aus ausgewählten Personen…",
    menuTitle: "Einen Teil des Stammbaums in eine neue Datei auslagern",
    title: "Neuer Stammbaum aus ausgewählten Personen",
    done: "Der neue Stammbaum aus den ausgewählten Personen ist gespeichert und geöffnet.",
    intro: (saved) =>
      "Wählen Sie die Personen, die der neue Stammbaum enthalten soll. Sie werden mit Fotos, Dokumenten und Gruppen übernommen; " +
      `Verbindungen zu nicht ausgewählten Personen entfallen. Der geöffnete Stammbaum bleibt${saved ? " in seiner Datei" : ""} unverändert.`,
    create: (n) => `Neuen Stammbaum anlegen (${n})`,
  },
  fr: {
    fileName: (name: string) => `${name} – sélection`,
    menu: "Nouvel arbre à partir des personnes choisies…",
    menuTitle: "Extraire une partie de l’arbre dans un nouveau fichier",
    title: "Nouvel arbre à partir des personnes choisies",
    done: "Le nouvel arbre créé à partir des personnes choisies est enregistré et ouvert.",
    intro: (saved) =>
      "Choisissez les personnes que le nouvel arbre doit contenir. Elles sont reprises avec leurs photos, documents et groupes ; " +
      `les liens vers les personnes non choisies sont omis. L’arbre ouvert reste inchangé${saved ? " dans son fichier" : ""}.`,
    create: (n) => `Créer le nouvel arbre (${n})`,
  },
  pl: {
    fileName: (name: string) => `${name} – wybór`,
    menu: "Nowe drzewo z zaznaczonych osób…",
    menuTitle: "Wydziel część drzewa do nowego pliku",
    title: "Nowe drzewo z zaznaczonych osób",
    done: "Nowe drzewo z zaznaczonych osób jest zapisane i otwarte.",
    intro: (saved) =>
      "Zaznacz osoby, które ma zawierać nowe drzewo. Zostaną przeniesione ze zdjęciami, dokumentami i grupami; " +
      `powiązania z niezaznaczonymi osobami zostaną pominięte. Otwarte drzewo pozostanie bez zmian${saved ? " w swoim pliku" : ""}.`,
    create: (n) => `Utwórz nowe drzewo (${n})`,
  },
  pt: {
    fileName: (name: string) => `${name} – seleção`,
    menu: "Nova árvore com as pessoas selecionadas…",
    menuTitle: "Separar parte da árvore num novo ficheiro",
    title: "Nova árvore com as pessoas selecionadas",
    done: "A nova árvore com as pessoas selecionadas está guardada e aberta.",
    intro: (saved) =>
      "Selecione as pessoas que a nova árvore deve conter. São copiadas com as fotografias, documentos e grupos; " +
      `as ligações a pessoas não selecionadas são omitidas. A árvore aberta fica inalterada${saved ? " no seu ficheiro" : ""}.`,
    create: (n) => `Criar nova árvore (${n})`,
  },
});
