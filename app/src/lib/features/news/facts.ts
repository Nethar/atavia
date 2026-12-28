// Popisky větví a zajímavosti okna Co přibylo, spočítané z nových předků.
import { displayName } from "$lib/labels";
import { growths } from "./layout";
import { life, village } from "./svg";
import { tx } from "./texts";
import type { News, NewsNode } from "./types";

/** Kolikrát se obec u lidí vyskytuje, od nejčastější; každý člověk ji počítá jednou. */
function villages(people: NewsNode[]): [string, number][] {
  const count = new Map<string, number>();
  for (const n of people) for (const v of new Set([village(n.birth), village(n.death)])) if (v) count.set(v, (count.get(v) ?? 0) + 1);
  return [...count].sort((a, b) => b[1] - a[1]);
}

/** Popisky nad většími novými větvemi: kde a kolik lidí přibylo. */
export const branchCaptions = (news: News) =>
  growths(news.nodes)
    .filter((g) => g.members.length >= 4)
    .map((g) => {
      const places = villages(g.members);
      return { ids: new Set(g.members.map((m) => m.person.id)), text: tx().caption(places[0]?.[0] ?? "", places.length > 1, g.members.length) };
    });

export function curiosities(news: News): string[] {
  const fresh = news.nodes.filter((n) => n.status === "new");
  const out: string[] = [];
  // nejstarší podle prvního známého roku (narození, jinak úmrtí)
  const first = (n: NewsNode) => Math.min(...[n.birth, n.death].flatMap((f) => (f.date.match(/\d{4}/g) ?? []).map(Number)));
  const oldest = fresh.filter((n) => Number.isFinite(first(n))).sort((a, b) => first(a) - first(b))[0];
  if (oldest) out.push(tx().oldest(displayName(oldest.person), life(oldest), village(oldest.birth) || village(oldest.death)));
  const [big, second] = growths(news.nodes);
  if (big && second && big.members.length >= 4 && big.members.length > second.members.length) out.push(tx().biggest(displayName(big.root.person), big.members.length));
  const places = villages(fresh).filter(([, n]) => n >= 3).slice(0, 4);
  if (places.length > 1) out.push(tx().places(places));
  const double = news.nodes.filter((n) => n.through.length);
  if (double.length) out.push(tx().double(double.slice(0, 5).map((n) => `${displayName(n.person)} (${n.through.length}×)`)));
  return out;
}
