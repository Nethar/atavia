// Kontrola nápovědy: PR, který mění rozhraní programu (app/src), musí zároveň upravit nápovědu
// (napoveda/, obrázky v site/img/napoveda/ nebo tipy v app/src/lib/features/help/),
// nebo v popisu PR výslovně napsat, proč nápověda změnu nepotřebuje:
//
//   Nápověda: beze změny, jen vnitřní úprava hledání
//
// Použití: node .github/scripts/help-check.mjs <soubor se seznamem změněných souborů>
// Popis PR se čte z proměnné prostředí PR_BODY.
import { readFileSync } from "node:fs";

/** Soubory, které mění to, co uživatel v programu vidí. */
export function touchesUi(file) {
  if (!file.startsWith("app/src/")) return false;
  // samotná nápověda a tipy
  if (file.startsWith("app/src/lib/features/help/")) return false;
  // testy jednotek nic nezobrazují
  return !/\.test\.(ts|js|mjs)$/.test(file);
}

/** Soubory nápovědy. */
export function isHelp(file) {
  return file.startsWith("napoveda/") || file.startsWith("site/img/napoveda/") || file.startsWith("app/src/lib/features/help/");
}

/** Výslovné „Nápověda: beze změny, <proč>“ v popisu PR (důvod je povinný). */
export function optOut(body) {
  const m = /^\s*[-*]?\s*Nápověda\s*:\s*beze změny\b[\s,.:;–-]*(.*)$/imu.exec(body ?? "");
  return m && m[1].trim().length >= 3 ? m[1].trim() : null;
}

/** Vrátí null, je-li vše v pořádku, jinak text chyby. */
export function check(files, body) {
  const ui = files.filter(touchesUi);
  if (!ui.length) return null;
  if (files.some(isHelp)) return null;
  if (optOut(body)) return null;
  return [
    "PR mění rozhraní programu, ale ne nápovědu:",
    ...ui.slice(0, 20).map((f) => `  ${f}`),
    ...(ui.length > 20 ? [`  … a dalších ${ui.length - 20}`] : []),
    "",
    "Doplňte do příslušné stránky v napoveda/ (a případně obrázky v site/img/napoveda/), co se pro uživatele změnilo.",
    "Pokud změna v nápovědě opravdu nic nemění, napište do popisu PR řádek s důvodem, např.:",
    "  Nápověda: beze změny, jen vnitřní úprava bez viditelného rozdílu",
  ].join("\n");
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const files = readFileSync(process.argv[2], "utf8").split("\n").map((s) => s.trim()).filter(Boolean);
  const error = check(files, process.env.PR_BODY ?? "");
  if (error) {
    console.error(error);
    process.exit(1);
  }
  const reason = optOut(process.env.PR_BODY ?? "");
  console.log(reason && !files.some(isHelp) ? `Nápověda beze změny: ${reason}` : "Nápověda v pořádku.");
}
