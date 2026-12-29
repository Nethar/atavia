// Nápověda pod polem data (příkaz `date_hint`, jádro calendar/date_hint.rs).
export type DateKind = "exact" | "about" | "before" | "after" | "between" | "estimated" | "calculated" | "period" | "unclear" | "text";

export type DateHint = {
  /** `null` u prázdného pole. */
  kind: DateKind | null;
  /** Jak program datum chápe („rok 1890, přibližně“). */
  meaning: string | null;
  /** Co je na datu špatně. */
  problem: string | null;
  /** Stejné datum s jiným upřesněním, pro štítky pod polem. */
  variants: { kind: DateKind; text: string }[];
};
