// Texty přenosné verze (ZIP pro Windows).
import { localized } from "$lib/i18n";

export const tx = localized({
  cs: {
    /** V okně O programu za číslem verze. */
    label: "přenosná verze",
    /** Místo seznamu záloh v okně Zálohy rodokmenu. */
    noBackups: "Používáte přenosnou verzi Atavie. Ta automatické zálohy nedělá, proto si soubor s rodokmenem občas zkopírujte i jinam.",
    damaged: (file: string) => `Soubor ${file} nejde bezpečně otevřít, je poškozený.`,
    /** Tlačítko v horní liště, když vyjde nová verze: otevře stránku Stažení. */
    download: (version: string) => `Stáhnout verzi ${version}`,
    /** V okně Aktualizace pod číslem nové verze. */
    updateHint: "Přenosná verze se neaktualizuje sama. Stáhněte si nový ZIP, zavřete Atavii a rozbalte ho přes starou složku. Nastavení i rodokmeny zůstanou.",
    openDownload: "Otevřít stránku Stažení",
    /** Rodokmen je na původním místě i na disku programu (portable.ts). */
    twoTitle: "Rodokmen je na dvou místech",
    twoText: (path: string, copy: string) =>
      `Rodokmen je v souboru ${path} i na disku, ze kterého běží program: ${copy}. Každý soubor se ukládá zvlášť. Který chcete otevřít?`,
    twoOpen: (disk: string) => `Otevřít z ${disk}`,
  },
  sk: {
    label: "prenosná verzia",
    noBackups: "Používate prenosnú verziu Atavie. Tá automatické zálohy nerobí, preto si súbor s rodokmeňom občas skopírujte aj inam.",
    damaged: (file) => `Súbor ${file} sa nedá bezpečne otvoriť, je poškodený.`,
    download: (version) => `Stiahnuť verziu ${version}`,
    updateHint: "Prenosná verzia sa neaktualizuje sama. Stiahnite si nový ZIP, zatvorte Ataviu a rozbaľte ho cez starý priečinok. Nastavenia aj rodokmene zostanú.",
    openDownload: "Otvoriť stránku Stiahnutie",
    twoTitle: "Rodokmeň je na dvoch miestach",
    twoText: (path, copy) =>
      `Rodokmeň je v súbore ${path} aj na disku, z ktorého beží program: ${copy}. Každý súbor sa ukladá zvlášť. Ktorý chcete otvoriť?`,
    twoOpen: (disk) => `Otvoriť z ${disk}`,
  },
  en: {
    label: "portable version",
    noBackups: "You are using the portable version of Atavia. It makes no automatic backups, so copy your family tree file somewhere else now and then.",
    damaged: (file) => `The file ${file} is damaged and cannot be opened safely.`,
    download: (version) => `Download version ${version}`,
    updateHint: "The portable version does not update itself. Download the new ZIP, close Atavia and extract it over the old folder. Your settings and family trees stay.",
    openDownload: "Open the Download page",
    twoTitle: "The family tree is in two places",
    twoText: (path, copy) =>
      `The family tree is in the file ${path} and also on the drive the program runs from: ${copy}. Each file is saved separately. Which one do you want to open?`,
    twoOpen: (disk) => `Open from ${disk}`,
  },
  de: {
    label: "portable Version",
    noBackups: "Sie verwenden die portable Version von Atavia. Sie legt keine automatischen Sicherungen an, kopieren Sie die Stammbaumdatei deshalb ab und zu an einen anderen Ort.",
    damaged: (file) => `Die Datei ${file} ist beschädigt und lässt sich nicht sicher öffnen.`,
    download: (version) => `Version ${version} herunterladen`,
    updateHint: "Die portable Version aktualisiert sich nicht selbst. Laden Sie die neue ZIP-Datei herunter, schließen Sie Atavia und entpacken Sie sie über den alten Ordner. Einstellungen und Stammbäume bleiben erhalten.",
    openDownload: "Download-Seite öffnen",
    twoTitle: "Der Stammbaum liegt an zwei Orten",
    twoText: (path, copy) =>
      `Der Stammbaum liegt in der Datei ${path} und auch auf dem Laufwerk, von dem das Programm läuft: ${copy}. Jede Datei wird getrennt gespeichert. Welche möchten Sie öffnen?`,
    twoOpen: (disk) => `Von ${disk} öffnen`,
  },
  fr: {
    label: "version portable",
    noBackups: "Vous utilisez la version portable d’Atavia. Elle ne fait pas de sauvegardes automatiques : copiez de temps en temps le fichier de votre arbre à un autre endroit.",
    damaged: (file) => `Le fichier ${file} est endommagé et ne peut pas être ouvert en toute sécurité.`,
    download: (version) => `Télécharger la version ${version}`,
    updateHint: "La version portable ne se met pas à jour toute seule. Téléchargez le nouveau ZIP, fermez Atavia et extrayez-le par-dessus l’ancien dossier. Vos réglages et vos arbres sont conservés.",
    openDownload: "Ouvrir la page Téléchargement",
    twoTitle: "L’arbre se trouve à deux endroits",
    twoText: (path, copy) =>
      `L’arbre se trouve dans le fichier ${path} et aussi sur le disque depuis lequel le programme est lancé : ${copy}. Chaque fichier est enregistré séparément. Lequel voulez-vous ouvrir ?`,
    twoOpen: (disk) => `Ouvrir depuis ${disk}`,
  },
  pl: {
    label: "wersja przenośna",
    noBackups: "Używasz przenośnej wersji Atavii. Nie tworzy ona automatycznych kopii zapasowych, dlatego co jakiś czas skopiuj plik z drzewem także w inne miejsce.",
    damaged: (file) => `Plik ${file} jest uszkodzony i nie można go bezpiecznie otworzyć.`,
    download: (version) => `Pobierz wersję ${version}`,
    updateHint: "Wersja przenośna nie aktualizuje się sama. Pobierz nowy plik ZIP, zamknij Atavię i rozpakuj go do starego folderu. Ustawienia i drzewa pozostaną.",
    openDownload: "Otwórz stronę Pobieranie",
    twoTitle: "Drzewo jest w dwóch miejscach",
    twoText: (path, copy) =>
      `Drzewo jest w pliku ${path}, a także na dysku, z którego działa program: ${copy}. Każdy plik zapisuje się osobno. Który chcesz otworzyć?`,
    twoOpen: (disk) => `Otwórz z ${disk}`,
  },
  pt: {
    label: "versão portátil",
    noBackups: "Está a usar a versão portátil do Atavia. Esta não faz cópias de segurança automáticas, por isso copie de vez em quando o ficheiro da árvore para outro local.",
    damaged: (file) => `O ficheiro ${file} está danificado e não pode ser aberto com segurança.`,
    download: (version) => `Transferir a versão ${version}`,
    updateHint: "A versão portátil não se atualiza sozinha. Transfira o novo ZIP, feche o Atavia e extraia-o por cima da pasta antiga. As definições e as árvores mantêm-se.",
    openDownload: "Abrir a página Transferir",
    twoTitle: "A árvore está em dois locais",
    twoText: (path, copy) =>
      `A árvore está no ficheiro ${path} e também no disco a partir do qual o programa está a funcionar: ${copy}. Cada ficheiro é guardado separadamente. Qual quer abrir?`,
    twoOpen: (disk) => `Abrir de ${disk}`,
  },
});
