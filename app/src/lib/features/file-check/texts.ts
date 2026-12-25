// Texty kontroly souboru rodokmenu (údaje, které na sebe nenavazují).
import { localized, pluralCs, pluralPl } from "$lib/i18n";

export const tx = localized({
  cs: {
    title: "Kontrola souboru",
    outside: (n: number, date: string) =>
      `Do souboru zapisoval jiný program (zjištěno ${date}) a ${n} ${pluralCs(n, "údaj", "údaje", "údajů")} teď správně nenavazuje na ostatní.`,
    ours: (n: number) =>
      `V rodokmenu ${pluralCs(n, "je", "jsou", "je")} ${n} ${pluralCs(n, "údaj, který", "údaje, které", "údajů, které")} správně nenavazuje na ostatní. Nejspíš je to chyba v programu.`,
    send: "Zkopírujte prosím podrobnosti a pošlete nám je na",
    calm: "S rodokmenem můžete dál pracovat. Nic se samo neopravilo ani nesmazalo.",
    restoreHint: "Můžete se vrátit k záloze z doby předtím.",
    privacy: "V podrobnostech nejsou jména ani jiné údaje z rodokmenu.",
    copy: "Zkopírovat podrobnosti",
    restore: "Obnovit ze zálohy…",
    inCheck: "Některé údaje v souboru na sebe správně nenavazují.",
    show: "Podrobnosti…",
  },
  sk: {
    title: "Kontrola súboru",
    outside: (n, date) =>
      `Do súboru zapisoval iný program (zistené ${date}) a ${n} ${pluralCs(n, "údaj", "údaje", "údajov")} teraz správne nenadväzuje na ostatné.`,
    ours: (n) =>
      `V rodokmeni ${pluralCs(n, "je", "sú", "je")} ${n} ${pluralCs(n, "údaj, ktorý", "údaje, ktoré", "údajov, ktoré")} správne nenadväzuje na ostatné. Pravdepodobne je to chyba v programe.`,
    send: "Skopírujte, prosím, podrobnosti a pošlite nám ich na",
    calm: "S rodokmeňom môžete ďalej pracovať. Nič sa samo neopravilo ani nezmazalo.",
    restoreHint: "Môžete sa vrátiť k zálohe z obdobia predtým.",
    privacy: "V podrobnostiach nie sú mená ani iné údaje z rodokmeňa.",
    copy: "Kopírovať podrobnosti",
    restore: "Obnoviť zo zálohy…",
    inCheck: "Niektoré údaje v súbore na seba správne nenadväzujú.",
    show: "Podrobnosti…",
  },
  en: {
    title: "File check",
    outside: (n, date) =>
      `Another program has written to this file (noticed on ${date}), and ${n} ${n === 1 ? "record is" : "records are"} no longer linked correctly.`,
    ours: (n) =>
      `${n} ${n === 1 ? "record in this tree is" : "records in this tree are"} not linked correctly. This is most likely a bug in the program.`,
    send: "Please copy the details and send them to us at",
    calm: "You can keep working with the tree. Nothing has been repaired or deleted automatically.",
    restoreHint: "You can go back to a backup made before that.",
    privacy: "The details contain no names or other data from your tree.",
    copy: "Copy details",
    restore: "Restore from backup…",
    inCheck: "Some records in the file are not linked correctly.",
    show: "Details…",
  },
  de: {
    title: "Dateiprüfung",
    outside: (n, date) =>
      `Ein anderes Programm hat in diese Datei geschrieben (festgestellt am ${date}); ${n} ${n === 1 ? "Eintrag ist" : "Einträge sind"} nicht mehr richtig verknüpft.`,
    ours: (n) =>
      `${n} ${n === 1 ? "Eintrag im Stammbaum ist" : "Einträge im Stammbaum sind"} nicht richtig verknüpft. Wahrscheinlich ist das ein Programmfehler.`,
    send: "Bitte kopieren Sie die Einzelheiten und senden Sie sie an",
    calm: "Sie können mit dem Stammbaum weiterarbeiten. Es wurde nichts automatisch repariert oder gelöscht.",
    restoreHint: "Sie können zu einer Sicherung aus der Zeit davor zurückkehren.",
    privacy: "Die Einzelheiten enthalten keine Namen oder andere Daten aus dem Stammbaum.",
    copy: "Einzelheiten kopieren",
    restore: "Aus Sicherung wiederherstellen…",
    inCheck: "Einige Einträge in der Datei sind nicht richtig verknüpft.",
    show: "Einzelheiten…",
  },
  pl: {
    title: "Kontrola pliku",
    outside: (n, date) =>
      `Inny program zapisywał w tym pliku (wykryto ${date}) i ${n} ${pluralPl(n, "wpis nie jest", "wpisy nie są", "wpisów nie jest")} już poprawnie ${pluralPl(n, "powiązany", "powiązane", "powiązanych")}.`,
    ours: (n) =>
      `W drzewie ${n} ${pluralPl(n, "wpis nie jest", "wpisy nie są", "wpisów nie jest")} poprawnie ${pluralPl(n, "powiązany", "powiązane", "powiązanych")}. Najpewniej to błąd programu.`,
    send: "Prosimy skopiować szczegóły i wysłać je na adres",
    calm: "Można dalej pracować z drzewem. Nic nie zostało automatycznie naprawione ani usunięte.",
    restoreHint: "Można wrócić do kopii zapasowej sprzed tej zmiany.",
    privacy: "Szczegóły nie zawierają nazwisk ani innych danych z drzewa.",
    copy: "Kopiuj szczegóły",
    restore: "Przywróć z kopii zapasowej…",
    inCheck: "Niektóre wpisy w pliku nie są poprawnie powiązane.",
    show: "Szczegóły…",
  },
  fr: {
    title: "Vérification du fichier",
    outside: (n, date) =>
      `Un autre programme a écrit dans ce fichier (constaté le ${date}) et ${n} ${n === 1 ? "donnée n’est plus correctement reliée" : "données ne sont plus correctement reliées"} aux autres.`,
    ours: (n) =>
      `${n} ${n === 1 ? "donnée de l’arbre n’est pas correctement reliée" : "données de l’arbre ne sont pas correctement reliées"} aux autres. Il s’agit probablement d’une erreur du programme.`,
    send: "Veuillez copier les détails et nous les envoyer à",
    calm: "Vous pouvez continuer à travailler sur l’arbre. Rien n’a été réparé ni supprimé automatiquement.",
    restoreHint: "Vous pouvez revenir à une sauvegarde antérieure.",
    privacy: "Les détails ne contiennent ni noms ni autres données de l’arbre.",
    copy: "Copier les détails",
    restore: "Restaurer une sauvegarde…",
    inCheck: "Certaines données du fichier ne sont pas correctement reliées.",
    show: "Détails…",
  },
  pt: {
    title: "Verificação do ficheiro",
    outside: (n, date) =>
      `Outro programa escreveu neste ficheiro (detetado em ${date}) e ${n} ${n === 1 ? "registo deixou de estar corretamente ligado" : "registos deixaram de estar corretamente ligados"}.`,
    ours: (n) =>
      `${n} ${n === 1 ? "registo da árvore não está corretamente ligado" : "registos da árvore não estão corretamente ligados"}. Trata-se provavelmente de um erro do programa.`,
    send: "Copie os detalhes e envie-os para",
    calm: "Pode continuar a trabalhar na árvore. Nada foi reparado nem eliminado automaticamente.",
    restoreHint: "Pode voltar a uma cópia de segurança anterior.",
    privacy: "Os detalhes não contêm nomes nem outros dados da árvore.",
    copy: "Copiar detalhes",
    restore: "Restaurar cópia de segurança…",
    inCheck: "Alguns registos do ficheiro não estão corretamente ligados.",
    show: "Detalhes…",
  },
});
