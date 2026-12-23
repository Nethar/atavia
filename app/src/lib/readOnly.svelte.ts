// Rodokmen otevřený jen pro čtení: do souboru nebo jeho složky nejde zapisovat. Údaje jdou
// prohlížet, ale nic, co by se neuložilo, se nenabízí k psaní. Stav nastavuje hlavní okno.

/** Do souboru otevřeného rodokmenu nejde zapisovat. */
export const treeFile = $state({ readOnly: false });
