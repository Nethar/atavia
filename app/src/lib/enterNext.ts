// Enter v jednořádkovém poli přeskočí na další pole formuláře (jako v Ancestry 1).
// Ve víceřádkovém poli Enter dál zalamuje řádek; Shift+Enter nic nepřeskakuje.

const FIELDS = "input:not([type=hidden]):not([disabled]), select:not([disabled]), textarea:not([disabled])";

/** `within`: jen pole uvnitř prvků s tímto selektorem (na kartě osoby oddíly formuláře). */
export function enterNext(node: HTMLElement, within?: string) {
  function onKey(e: KeyboardEvent) {
    if (e.key !== "Enter" || e.shiftKey || e.altKey || e.ctrlKey || e.metaKey || e.isComposing || e.defaultPrevented) return;
    const el = e.target as HTMLElement;
    if (!(el instanceof HTMLInputElement) || ["checkbox", "radio", "button", "submit", "file"].includes(el.type)) return;
    const own = (f: HTMLElement) => !within || !!f.closest(within);
    if (!own(el)) return;
    const fields = [...node.querySelectorAll<HTMLElement>(FIELDS)].filter((f) => own(f) && f.offsetParent !== null && !f.matches(":disabled"));
    const next = fields[fields.indexOf(el) + 1];
    if (!next) return;
    e.preventDefault();
    next.focus();
    if (next instanceof HTMLInputElement) next.select();
  }
  node.addEventListener("keydown", onKey);
  return { destroy: () => node.removeEventListener("keydown", onKey) };
}
