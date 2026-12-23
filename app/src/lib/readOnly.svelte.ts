// Rodokmen otevřený jen k prohlížení: do souboru nebo jeho složky nejde zapisovat, nebo je
// rodokmen zamčený (features/tree-lock). Údaje jdou prohlížet, ale nic, co by se neuložilo,
// se nenabízí k psaní. Stav nastavuje hlavní okno.
import { t } from "$lib/i18n";
import { tx as lockTx } from "$lib/features/tree-lock/texts";

/** Otevřený rodokmen jde jen prohlížet; `locked` = protože je zamčený. */
export const treeFile = $state({ readOnly: false, locked: false });

/** Proč rodokmen nejde upravit a co s tím. */
export const readOnlyNote = () => (treeFile.locked ? lockTx().refused : t().app.readOnlyEdit);
