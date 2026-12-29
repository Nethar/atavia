// Jeden vzhled boxů pro všechny stromy i Moje stromy: změna v kterémkoli okně
// platí hned všude a pamatuje si ji počítač (i pro další rodokmeny).
import { canonicalStyle, normalizeStyle, savedTreeStyle, saveTreeStyle, type BoxStyle } from "../boxStyle";

const state = $state<{ style: BoxStyle }>({ style: savedTreeStyle() });

export function treeStyle(): BoxStyle {
  return state.style;
}

export function setTreeStyle(style: BoxStyle) {
  state.style = style;
  saveTreeStyle(style);
}

/** Změní jen některé volby vzhledu (panel Nastavení stromu). */
export function changeTreeStyle(patch: Partial<BoxStyle>) {
  setTreeStyle(canonicalStyle(normalizeStyle({ ...$state.snapshot(state.style), ...patch })));
}
