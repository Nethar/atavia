// Při jednom spuštění programu se samo ukáže nejvýš jedno okno, na které uživatel nečeká:
// uvítání, velké novinky, Podpořte Atavii, nebo Tip dne (v tomto pořadí přednosti).
let taken = false;

/** Zabere místo pro okno při spuštění; `false` = už ho má jiné okno, tohle počká na jindy. */
export function claimStart(): boolean {
  if (taken) return false;
  taken = true;
  return true;
}

export function startTaken(): boolean {
  return taken;
}
