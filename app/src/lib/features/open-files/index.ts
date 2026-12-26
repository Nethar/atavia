// Otevírání rodokmenů z průzkumníka (dvojklik na soubor, „Otevřít v programu“)
// a z druhého spuštění programu, které soubor předá již otevřenému oknu.
import OpenFiles from "./OpenFiles.svelte";

export const background = OpenFiles;
export { openAtStart } from "./opening";
