// Žádost z nabídky pro strom: otevřít tisk, přepnout na vějíř, nebo ukázat, co je u předků doložené.
// Hlavní okno přepne na záložku Strom a strom (TreeView, FanChart) žádost vyřídí.
export const treeRequest = $state<{ print: boolean; fan: boolean; evidence: boolean }>({ print: false, fan: false, evidence: false });
