// Soubor webu, u kterého se počítá, kolikrát si ho program vyžádal. Když počítání selže, soubor se vydá stejně.
import { count } from "./counts.js";

const SYSTEM = /^(windows|macos|linux)-(x86_64|x86|aarch64)$/;
const KIND = /^(setup|msi|portable|deb|rpm|appimage|app|other)$/;

/**
 * Název, pod kterým se dotaz počítá: „start|2.1.33|windows-x86_64|portable“. Nečekaná hodnota se počítá jako
 * „?“, aby nevznikaly vymyšlené názvy; u verze je to i taková, která ještě vyjít nemohla (podle `latest`).
 */
export function countName(name, params, latest) {
  const parse = (v) => /^(\d{1,3})\.(\d{1,3})\.(\d{1,4})$/.exec(v ?? "")?.slice(1).map(Number);
  const v = parse(params.get("v"));
  const top = parse(latest);
  let version = "?";
  if (v && top && v[0] === top[0]) {
    // nová verze se může zeptat dřív, než se web nasadí
    const known = v[1] === top[1] ? v[2] <= top[2] + 1 : v[1] < top[1] ? v[2] <= 200 : v[1] === top[1] + 1 && v[2] === 0;
    if (known) version = v.join(".");
  }
  const allowed = (key, test) => (test.test(params.get(key) ?? "") ? params.get(key) : "?");
  return [name, version, allowed("os", SYSTEM), allowed("kind", KIND)].join("|");
}

export const counted = (name) => async ({ request, env, next, waitUntil }) => {
  const res = await next();
  if (request.method === "GET" && res.status === 200) {
    const copy = res.clone();
    waitUntil(
      (async () => {
        const latest = await copy.json().then((j) => j.version, () => null);
        await count(env.SOUBORY, countName(name, new URL(request.url).searchParams, latest), { folder: "dotazy" });
      })(),
    );
  }
  return res;
};
