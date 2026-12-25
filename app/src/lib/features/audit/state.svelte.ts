// Poslední výsledek kontroly: po přechodu na osobu a novém otevření okna zůstane.
import type { TreeIssue } from "../search/api";

export const lastCheck = $state({
  issues: null as TreeIssue[] | null,
  /** Soubor rodokmenu, ke kterému výsledek patří. */
  path: undefined as string | null | undefined,
  /** Jak dlouho poslední kontrola trvala (ms). */
  cost: 0,
  kind: "" as TreeIssue["kind"] | "",
});

/** Stálé klíče řádků: po obnovení zmizí jen vyřešené, ostatní zůstanou na místě. */
export function uniqueKeys(issues: TreeIssue[]): string[] {
  const seen = new Map<string, number>();
  return issues.map((i) => {
    const key = `${i.person.id} ${i.kind} ${i.message}`;
    const n = seen.get(key) ?? 0;
    seen.set(key, n + 1);
    return `${key} ${n}`;
  });
}
