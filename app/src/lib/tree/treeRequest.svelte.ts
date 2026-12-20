// Žádost z nabídky Tisk a export pro strom: otevřít tisk, nebo přepnout na vějíř.
// Hlavní okno přepne na záložku Strom a strom (TreeView, FanChart) žádost vyřídí.
export const treeRequest = $state<{ print: boolean; fan: boolean }>({ print: false, fan: false });
