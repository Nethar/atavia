// Počty stažení instalaček z GitHub Releases a z vlastní domény po verzích a po dnech.
// GitHub ukazuje u každého souboru jen celkový počet stažení a při novém sestavení
// verze staré soubory i s jejich počty maže. Proto si počty průběžně zapisujeme do větve
// „download-stats“ (jen čísla souborů, žádné údaje o lidech) a z nich sestavujeme stats.json
// pro stránku site/statistiky.html.
//
// node download-stats.mjs snapshot <popis>   zapíše aktuální počty jako nový soubor do větve
//                                            (přes API, bez checkoutu; může běžet souběžně)
// node download-stats.mjs build <adresář>    z adresáře s checkoutem větve sestaví stats.json
// Proměnné GITHUB_TOKEN (nebo GH_TOKEN) a GITHUB_REPOSITORY; DRY_RUN=1 snímek jen vypíše.
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { UPDATE_PREFIX } from "./updater-platforms.mjs";

export const BRANCH = "download-stats";
const repo = process.env.GITHUB_REPOSITORY ?? "nethar/atavia";
const token = process.env.GITHUB_TOKEN ?? process.env.GH_TOKEN;
const headers = {
  ...(token ? { Authorization: `Bearer ${token}` } : {}),
  "X-GitHub-Api-Version": "2022-11-28",
};

async function api(path, init = {}) {
  const res = await fetch(`https://api.github.com/repos/${repo}${path}`, {
    ...init,
    headers: { ...headers, ...init.headers },
  });
  if (!res.ok) {
    const err = new Error(`${init.method ?? "GET"} ${path}: ${res.status} ${await res.text()}`);
    err.status = res.status;
    throw err;
  }
  return res.status === 204 ? null : res.json();
}

const post = (path, body, method = "POST") =>
  api(path, { method, body: JSON.stringify(body), headers: { "Content-Type": "application/json" } });

/** Číslo verze v názvu souboru (Atavia.2_2.0.95_x64-setup.exe, Atavia.2-2.0.95-1.x86_64.rpm). */
export function versionOf(name) {
  return name.match(/[_-](\d+\.\d+\.\d+(?:-(?:alpha|beta|rc)\.\d+)?)[_-]/)?.[1] ?? null;
}

/** Druh souboru: instalačka podle systému, aktualizace podle systému, kontrola při spuštění, kontrola během práce, nebo nic. */
export function kindOf(name) {
  if (name === "latest.json") return "check"; // při spuštění = počet spuštění
  if (name === "latest-hourly.json") return "hourly"; // starší verze: každou hodinu běhu
  if (name === "latest-half-hourly.json") return "halfHourly"; // každou půlhodinu, kdy se v programu pracovalo
  if (/\.sig$/.test(name)) return null; // podpisy stahuje jen sestavení latest.json
  if (/\.app\.tar\.gz$/.test(name)) return "macUpdate";
  if (/\.(dmg)$/.test(name)) return "macos";
  const update = name.startsWith(UPDATE_PREFIX); // kopie, kterou stahují jen aktualizace
  if (/(\.msi|\.exe|-portable\.zip)$/.test(name)) return update ? "winUpdate" : "windows";
  if (/\.(deb|rpm|AppImage)$/.test(name)) return update ? "linuxUpdate" : "linux";
  return null;
}

/** Přenosná verze (ZIP). Počítá se i do Windows; sama se neaktualizuje, takže kopii update_ nemá. */
export const isPortable = (name) => /-portable\.zip$/.test(name) && !name.startsWith(UPDATE_PREFIX);

/** Aktuální počty u všech vydání; soubory bez čísla verze dostanou verzi souseda nahraného nejblíž. */
async function currentCounts() {
  const assets = [];
  for (let page = 1; ; page++) {
    const releases = await api(`/releases?per_page=100&page=${page}`);
    for (const r of releases) {
      if (r.draft) continue; // soubory teprve připravené k vydání (mac-release.mjs)
      const tagVersion = r.tag_name.match(/^v(\d.*)$/)?.[1] ?? null;
      const versioned = r.assets.filter((a) => versionOf(a.name));
      for (const a of r.assets) {
        if (!kindOf(a.name)) continue;
        let v = versionOf(a.name) ?? tagVersion;
        if (!v && versioned.length) {
          const t = Date.parse(a.created_at);
          v = versionOf(
            versioned.reduce((best, b) =>
              Math.abs(Date.parse(b.created_at) - t) < Math.abs(Date.parse(best.created_at) - t) ? b : best,
            ).name,
          );
        }
        assets.push({ r: r.tag_name, id: a.id, n: a.name, v, a: a.created_at, c: a.download_count });
      }
    }
    if (releases.length < 100) break;
  }
  return assets;
}

/** Počty stažení z vlastní domény (functions/soubory); když neodpoví, snímek se zapíše bez nich. */
async function domainCounts() {
  try {
    const res = await fetch("https://atavia.cz/soubory/pocty.json", { signal: AbortSignal.timeout(20000) });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    return domainAssets(await res.json());
  } catch (e) {
    console.log(`::warning::Počty z vlastní domény se nenačetly: ${e.message}`);
    return [];
  }
}

const DOMAIN_ID = "web:"; // začátek id souborů z vlastní domény, GitHub má id číselná

/** Počty z vlastní domény ve stejném tvaru jako z GitHubu. */
export function domainAssets(counts) {
  return counts
    .filter((f) => kindOf(f.n) && versionOf(f.n))
    .map((f) => ({ r: "web", id: DOMAIN_ID + f.n, n: f.n, v: versionOf(f.n), a: f.a, c: f.c }));
}

/** Založí větev se statistikami (bez historie s kódem), pokud ještě není. */
async function ensureBranch() {
  try {
    await api(`/git/ref/heads/${BRANCH}`);
    return;
  } catch (e) {
    if (e.status !== 404) throw e;
  }
  const tree = await post("/git/trees", {
    tree: [
      {
        path: "README.md",
        mode: "100644",
        type: "blob",
        content:
          "Počty stažení souborů z GitHub Releases, zapisované automaticky (.github/workflows/download-stats.yml).\n" +
          "snapshots/ = jednotlivé snímky, stats.json = souhrn pro stránku statistiky.html.\n",
      },
    ],
  });
  const commit = await post("/git/commits", { message: "Statistiky stažení", tree: tree.sha, parents: [] });
  try {
    await post("/git/refs", { ref: `refs/heads/${BRANCH}`, sha: commit.sha });
  } catch (e) {
    if (e.status !== 422) throw e; // mezitím ji založil souběžný job
  }
}

async function snapshot(label) {
  const t = new Date().toISOString();
  const data = { t, label, assets: [...(await currentCounts()), ...(await domainCounts())] };
  const json = JSON.stringify(data);
  if (process.env.DRY_RUN) {
    console.log(JSON.stringify(data, null, 2));
    return;
  }
  await ensureBranch();
  const safe = label.replace(/[^\w.-]+/g, "-").slice(0, 40);
  const path = `snapshots/${t.slice(0, 7)}/${t.replace(/[:.]/g, "-")}-${safe}.json`;
  for (let attempt = 1; ; attempt++) {
    try {
      await post(
        `/contents/${path}`,
        { message: `Snímek ${t} (${label})`, content: Buffer.from(json).toString("base64"), branch: BRANCH },
        "PUT",
      );
      console.log(`Zapsáno ${path} (${data.assets.length} souborů)`);
      return;
    } catch (e) {
      // 409/422: větev se mezitím posunula (souběžný snímek)
      if (attempt >= 6 || ![409, 422, 500, 502, 503].includes(e.status)) throw e;
      await new Promise((r) => setTimeout(r, attempt * 1500 + Math.random() * 1000));
    }
  }
}

/** Den v českém čase (YYYY-MM-DD). */
const dayOf = (iso) => new Date(iso).toLocaleDateString("sv-SE", { timeZone: "Europe/Prague" });

/**
 * Z řady snímků spočítá přírůstky. Soubor se pozná podle id (znovu nahraný soubor má nové id
 * a počítá od nuly). Co soubor nasbíral před prvním snímkem, jde do „before“ (bez dne).
 */
export function aggregate(snapshots) {
  snapshots.sort((x, y) => x.t.localeCompare(y.t));
  const start = snapshots[0]?.t ?? null;
  const last = new Map(); // id → počet
  const versions = new Map();
  const checks = {};
  const hourly = {};
  const version = (v) => {
    if (!versions.has(v))
      versions.set(v, {
        version: v,
        released: null,
        total: 0,
        before: 0,
        windows: 0,
        macos: 0,
        linux: 0,
        macUpdate: 0,
        winUpdate: 0,
        linuxUpdate: 0,
        portable: null, // z toho přenosná verze (už je ve windows); null = verze ji neměla
        domain: null, // z toho z vlastní domény; null = verze tam nebyla
        split: false, // nové instalace jdou odlišit od aktualizací na všech systémech
        daily: {},
        series: [],
      });
    return versions.get(v);
  };
  for (const s of snapshots) {
    const touched = new Set();
    for (const a of s.assets) {
      const kind = kindOf(a.n);
      if (!kind) continue;
      const prev = last.get(a.id);
      last.set(a.id, a.c);
      const delta = prev === undefined ? a.c : Math.max(0, a.c - prev);
      const fromBefore = prev === undefined && a.a < start;
      if (kind === "check" || kind === "hourly" || kind === "halfHourly") {
        const perDay = kind === "check" ? checks : hourly;
        const amount = kind === "halfHourly" ? delta / 2 : delta; // hourly je v hodinách
        if (!fromBefore && delta) perDay[dayOf(s.t)] = (perDay[dayOf(s.t)] ?? 0) + amount;
        continue;
      }
      if (!a.v) continue;
      const v = version(a.v);
      if (!v.released || a.a < v.released) v.released = a.a;
      touched.add(v);
      if (kind === "winUpdate" || kind === "linuxUpdate") v.split = true;
      const portable = isPortable(a.n);
      if (portable) v.portable ??= 0;
      const domain = String(a.id).startsWith(DOMAIN_ID);
      if (domain) v.domain ??= 0;
      if (!delta) continue;
      if (portable) v.portable += delta;
      if (domain) v.domain += delta;
      v.total += delta;
      v[kind] += delta;
      if (fromBefore) v.before += delta;
      else v.daily[dayOf(s.t)] = (v.daily[dayOf(s.t)] ?? 0) + delta;
    }
    for (const v of touched) {
      const point = v.series.at(-1);
      if (!point || point[1] !== v.total) v.series.push([s.t, v.total]);
    }
  }
  const list = [...versions.values()].sort((x, y) => x.released.localeCompare(y.released));
  const updated = new Date().toISOString();
  for (const v of list) v.series = trimSeries(v.series, v.released, updated);
  return { updated, start, snapshots: snapshots.length, versions: list, checks, hourly };
}

/**
 * Stránka z řady počtů potřebuje jen první týden po vydání (počty za 1, 3 a 7 dní) a poslední
 * dva dny (stažení za 24 hodin). Ostatní body se do stats.json nedávají, aby nerostl
 * s každým snímkem; celá historie zůstává ve snímcích.
 */
export function trimSeries(series, released, now) {
  const early = Date.parse(released) + 8 * 86400000;
  const late = Date.parse(now) - 2 * 86400000;
  return series.filter(([t], i) => i === series.length - 1 || Date.parse(t) <= early || Date.parse(t) >= late);
}

function build(dir) {
  const snapshots = [];
  const root = join(dir, "snapshots");
  if (existsSync(root))
    for (const month of readdirSync(root))
      for (const file of readdirSync(join(root, month)))
        if (file.endsWith(".json")) snapshots.push(JSON.parse(readFileSync(join(root, month, file), "utf8")));
  const stats = aggregate(snapshots);
  writeFileSync(join(dir, "stats.json"), JSON.stringify(stats));
  console.log(`stats.json: ${stats.snapshots} snímků, ${stats.versions.length} verzí`);
}

const [mode, arg] = process.argv.slice(2);
if (mode === "snapshot") await snapshot(arg ?? "ručně");
else if (mode === "build") build(arg ?? ".");
else if (mode) {
  console.error("Použití: download-stats.mjs snapshot <popis> | build <adresář>");
  process.exit(1);
}
