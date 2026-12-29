// Žádost z nabídky pro strom: otevřít tisk, přepnout na vějíř, ukázat, co je u předků doložené, nebo jejich pokrytí.
// Hlavní okno přepne na záložku Strom a strom (TreeView, FanChart) žádost vyřídí.
export const treeRequest = $state<{ print: boolean; fan: boolean; evidence: boolean; coverage: boolean }>({ print: false, fan: false, evidence: false, coverage: false });
