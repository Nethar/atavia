// Texty pro Soubor › Uložit kopii… (položka nabídky je v i18n, menu.saveCopy).
import { localized } from "$lib/i18n";

export const tx = localized({
  cs: {
    title: "Vyberte, kam uložit kopii rodokmenu. Dál budete pracovat v původním souboru.",
    saving: "Ukládám kopii…",
    // file = název souboru kopie
    saved: (file: string) => `✓ Kopie uložena: ${file}. Dál pracujete v původním souboru.`,
  },
  sk: {
    title: "Vyberte, kam uložiť kópiu rodokmeňa. Ďalej budete pracovať v pôvodnom súbore.",
    saving: "Ukladám kópiu…",
    saved: (file) => `✓ Kópia uložená: ${file}. Ďalej pracujete v pôvodnom súbore.`,
  },
  en: {
    title: "Choose where to save a copy of the family tree. You will keep working in the original file.",
    saving: "Saving the copy…",
    saved: (file) => `✓ Copy saved: ${file}. You are still working in the original file.`,
  },
  de: {
    title: "Wählen Sie, wo die Kopie des Stammbaums gespeichert wird. Sie arbeiten in der Originaldatei weiter.",
    saving: "Kopie wird gespeichert…",
    saved: (file) => `✓ Kopie gespeichert: ${file}. Sie arbeiten weiter in der Originaldatei.`,
  },
  pl: {
    title: "Wybierz, gdzie zapisać kopię drzewa. Nadal będziesz pracować w pierwotnym pliku.",
    saving: "Zapisywanie kopii…",
    saved: (file) => `✓ Zapisano kopię: ${file}. Nadal pracujesz w pierwotnym pliku.`,
  },
  fr: {
    title: "Choisissez où enregistrer la copie de l’arbre. Vous continuerez à travailler dans le fichier d’origine.",
    saving: "Enregistrement de la copie…",
    saved: (file) => `✓ Copie enregistrée : ${file}. Vous travaillez toujours dans le fichier d’origine.`,
  },
  pt: {
    title: "Escolha onde guardar a cópia da árvore. Continuará a trabalhar no ficheiro original.",
    saving: "A guardar a cópia…",
    saved: (file) => `✓ Cópia guardada: ${file}. Continua a trabalhar no ficheiro original.`,
  },
});
