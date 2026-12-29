// Levý pruh: jestli je tenký a která vlastní tlačítka v něm jsou. Pamatuje se v počítači.
import { ACTIONS, MAX_ACTIONS, type ActionId } from "./actions";

const KEY = "sideBar";
/** Šířka pruhu v bodech (i s čarou vpravo). */
const WIDE = 66;
const THIN = 40;

function load(): { thin: boolean; actions: ActionId[] } {
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    const known = (Array.isArray(saved.actions) ? saved.actions : []).filter((id: unknown) => ACTIONS.some((a) => a.id === id));
    return { thin: saved.thin === true, actions: [...new Set<ActionId>(known)].slice(0, MAX_ACTIONS) };
  } catch {
    return { thin: false, actions: [] };
  }
}

const state = $state(load());

function change(next: Partial<typeof state>) {
  Object.assign(state, next);
  localStorage.setItem(KEY, JSON.stringify({ thin: state.thin, actions: state.actions }));
}

export const sideBar = {
  get thin() {
    return state.thin;
  },
  get width() {
    return state.thin ? THIN : WIDE;
  },
  get actions() {
    return state.actions;
  },
  toggleThin: () => change({ thin: !state.thin }),
  /** Přidá tlačítko na konec, nebo ho odebere. */
  toggleAction(id: ActionId) {
    if (state.actions.includes(id)) change({ actions: state.actions.filter((a) => a !== id) });
    else if (state.actions.length < MAX_ACTIONS) change({ actions: [...state.actions, id] });
  },
};
