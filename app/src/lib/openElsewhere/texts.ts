// Texty upozornění „rodokmen je otevřený na jiném počítači“.
import { localized, pluralCs, pluralPl } from "$lib/i18n";

export const tx = localized({
  cs: {
    title: "Rodokmen je otevřený jinde",
    text: (computer: string, minutes: number) =>
      `Rodokmen je otevřený na počítači ${computer} (naposledy ${minutes < 1 ? "před chvílí" : `před ${minutes} ${pluralCs(minutes, "minutou", "minutami", "minutami")}`}). Když budete pracovat na obou, jedny změny se ztratí.`,
    openAnyway: "Přesto otevřít",
  },
  sk: {
    title: "Rodokmeň je otvorený inde",
    text: (computer, minutes) =>
      `Rodokmeň je otvorený na počítači ${computer} (naposledy ${minutes < 1 ? "pred chvíľou" : `pred ${minutes} ${pluralCs(minutes, "minútou", "minútami", "minútami")}`}). Ak budete pracovať na oboch, jedny zmeny sa stratia.`,
    openAnyway: "Napriek tomu otvoriť",
  },
  en: {
    title: "Family tree is open elsewhere",
    text: (computer, minutes) =>
      `The family tree is open on the computer ${computer} (last active ${minutes < 1 ? "a moment ago" : `${minutes} ${minutes === 1 ? "minute" : "minutes"} ago`}). If you work on both, one set of changes will be lost.`,
    openAnyway: "Open anyway",
  },
  de: {
    title: "Stammbaum ist anderswo geöffnet",
    text: (computer, minutes) =>
      `Der Stammbaum ist auf dem Computer ${computer} geöffnet (zuletzt aktiv ${minutes < 1 ? "vor einem Moment" : `vor ${minutes} ${minutes === 1 ? "Minute" : "Minuten"}`}). Wenn Sie auf beiden arbeiten, gehen Änderungen verloren.`,
    openAnyway: "Trotzdem öffnen",
  },
  pl: {
    title: "Drzewo jest otwarte gdzie indziej",
    text: (computer, minutes) =>
      `Drzewo jest otwarte na komputerze ${computer} (ostatnio ${minutes < 1 ? "przed chwilą" : `${minutes} ${pluralPl(minutes, "minutę", "minuty", "minut")} temu`}). Jeśli będziesz pracować na obu, część zmian przepadnie.`,
    openAnyway: "Otwórz mimo to",
  },
  fr: {
    title: "L’arbre est ouvert ailleurs",
    text: (computer, minutes) =>
      `L’arbre est ouvert sur l’ordinateur ${computer} (actif ${minutes < 1 ? "à l’instant" : `il y a ${minutes} min`}). Si vous travaillez sur les deux, une partie des modifications sera perdue.`,
    openAnyway: "Ouvrir quand même",
  },
  pt: {
    title: "A árvore está aberta noutro lado",
    text: (computer, minutes) =>
      `A árvore está aberta no computador ${computer} (ativa ${minutes < 1 ? "há instantes" : `há ${minutes} min`}). Se trabalhar nos dois, uma parte das alterações perde-se.`,
    openAnyway: "Abrir mesmo assim",
  },
});
