// Panel „Nastavení stromu“ vpravo vedle stromu: otevřený nebo zavřený, společně pro strom
// i vějíř; program si to pamatuje.
const KEY = "treeSettingsOpen";
const state = $state({ open: localStorage.getItem(KEY) === "1" });

function set(open: boolean) {
  state.open = open;
  localStorage.setItem(KEY, open ? "1" : "0");
}

export const settingsPanel = {
  get open() {
    return state.open;
  },
  toggle: () => set(!state.open),
  close: () => set(false),
};
