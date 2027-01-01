// Název rodokmenu v horní liště a poznámka, čím se liší od jména souboru.
import { localized } from "$lib/i18n";

export const tx = localized({
  cs: {
    /** Titulek okna (a hlavní panel): název rodokmenu a jméno jeho souboru, vždy obojí. */
    windowTitle: (name: string, file: string) => `${name} (soubor ${file})`,
    /** Bublina u názvu v horní liště; file = jméno souboru s příponou, null = rodokmen bez souboru. */
    hint: (file: string | null) => `Název rodokmenu${file ? ` · soubor ${file}` : ""} · kliknutím změníte`,
    /** Totéž u rodokmenu, který jde jen prohlížet. */
    hintReadOnly: (file: string | null) => `Název rodokmenu${file ? ` · soubor ${file}` : ""} · kliknutím ukážete údaje`,
    /** Poznámka u názvu v Údajích o rodokmenu. */
    note: "Název se ukazuje nahoře v okně a nezávisí na jménu souboru: změna názvu nepřejmenuje soubor a přejmenování souboru ani „Uložit jako“ nezmění název.",
    /** Nadpis v Údajích o rodokmenu: zámek a heslo. */
    protection: "Ochrana",
  },
  sk: {
    windowTitle: (name, file) => `${name} (súbor ${file})`,
    hint: (file) => `Názov rodokmeňa${file ? ` · súbor ${file}` : ""} · kliknutím zmeníte`,
    hintReadOnly: (file) => `Názov rodokmeňa${file ? ` · súbor ${file}` : ""} · kliknutím zobrazíte údaje`,
    note: "Názov sa zobrazuje hore v okne a nezávisí od mena súboru: zmena názvu nepremenuje súbor a premenovanie súboru ani „Uložiť ako“ nezmení názov.",
    protection: "Ochrana",
  },
  en: {
    windowTitle: (name, file) => `${name} (file ${file})`,
    hint: (file) => `Tree title${file ? ` · file ${file}` : ""} · click to change`,
    hintReadOnly: (file) => `Tree title${file ? ` · file ${file}` : ""} · click to show details`,
    note: "The title is shown at the top of the window and is separate from the file name: changing it does not rename the file, and renaming the file or using “Save as” does not change it.",
    protection: "Protection",
  },
  de: {
    windowTitle: (name, file) => `${name} (Datei ${file})`,
    hint: (file) => `Titel des Stammbaums${file ? ` · Datei ${file}` : ""} · zum Ändern klicken`,
    hintReadOnly: (file) => `Titel des Stammbaums${file ? ` · Datei ${file}` : ""} · klicken, um die Angaben anzuzeigen`,
    note: "Der Titel steht oben im Fenster und ist vom Dateinamen unabhängig: Wird er geändert, bleibt der Dateiname gleich; Umbenennen der Datei oder „Speichern unter“ ändert ihn nicht.",
    protection: "Schutz",
  },
  pl: {
    windowTitle: (name, file) => `${name} (plik ${file})`,
    hint: (file) => `Nazwa drzewa${file ? ` · plik ${file}` : ""} · kliknij, aby zmienić`,
    hintReadOnly: (file) => `Nazwa drzewa${file ? ` · plik ${file}` : ""} · kliknij, aby zobaczyć informacje`,
    note: "Nazwa jest widoczna u góry okna i nie zależy od nazwy pliku: jej zmiana nie zmienia nazwy pliku, a zmiana nazwy pliku ani „Zapisz jako” nie zmienia nazwy drzewa.",
    protection: "Ochrona",
  },
  fr: {
    windowTitle: (name, file) => `${name} (fichier ${file})`,
    hint: (file) => `Titre de l’arbre${file ? ` · fichier ${file}` : ""} · cliquez pour le modifier`,
    hintReadOnly: (file) => `Titre de l’arbre${file ? ` · fichier ${file}` : ""} · cliquez pour afficher les informations`,
    note: "Le titre s’affiche en haut de la fenêtre et ne dépend pas du nom du fichier : le modifier ne renomme pas le fichier, et renommer le fichier ou utiliser « Enregistrer sous » ne le modifie pas.",
    protection: "Protection",
  },
  pt: {
    windowTitle: (name, file) => `${name} (ficheiro ${file})`,
    hint: (file) => `Nome da árvore${file ? ` · ficheiro ${file}` : ""} · clique para alterar`,
    hintReadOnly: (file) => `Nome da árvore${file ? ` · ficheiro ${file}` : ""} · clique para ver os dados`,
    note: "Este nome aparece no topo da janela e é independente do nome do ficheiro: alterá-lo não muda o nome do ficheiro, e mudar o nome do ficheiro ou usar «Guardar como» não o altera.",
    protection: "Proteção",
  },
});
