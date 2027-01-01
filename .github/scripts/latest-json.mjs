// Sestaví latest.json pro Tauri updater z podepsaných souborů jednoho vydání a nahraje ho k němu.
// Běží až po všech sestaveních: souběžné nahrávání latest.json z jednotlivých jobů se navzájem přepisovalo.
// Použití: node latest-json.mjs <tag> [verze]   (proměnné GITHUB_TOKEN a GITHUB_REPOSITORY; DRY_RUN=1 jen vypíše)
// S verzí bere jen soubory této verze: ve vydání můžou být ještě soubory předchozí verze,
// které se smažou až po zápisu latest.json.
// FILES_JSON = seznam souborů ověřených na vlastní doméně (files-cloudflare.sh release). Když existuje,
// aktualizace z latest.json na GitHubu se stahují odtud a kopie latest.json pro doménu (DOMAIN_JSON)
// ukazuje na GitHub: program zkouší obě nabídky po sobě, takže výpadek jednoho místa nevadí.
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { domainUpdateUrl, pickAssets, updateCopyName } from "./updater-platforms.mjs";

const [tag, wanted] = process.argv.slice(2);
const repo = process.env.GITHUB_REPOSITORY;
const headers = {
  Authorization: `Bearer ${process.env.GITHUB_TOKEN}`,
  "X-GitHub-Api-Version": "2022-11-28",
};

async function api(path, init = {}) {
  const res = await fetch(`https://api.github.com/repos/${repo}${path}`, { ...init, headers: { ...headers, ...init.headers } });
  if (!res.ok) throw new Error(`${init.method ?? "GET"} ${path}: ${res.status} ${await res.text()}`);
  return res;
}

// Release podle tagu najde i koncept (draft), který /releases/tags/ nevrací.
const releases = await (await api("/releases?per_page=50")).json();
const release = releases.find((r) => r.tag_name === tag);
if (!release) throw new Error(`Vydání ${tag} nenalezeno`);

const uploadUrl = release.upload_url.replace(/\{.*\}$/, "");

async function remove(name) {
  for (const old of release.assets.filter((a) => a.name === name)) {
    await api(`/releases/assets/${old.id}`, { method: "DELETE" });
  }
}

async function upload(name, type, body) {
  const res = await fetch(`${uploadUrl}?name=${encodeURIComponent(name)}`, {
    method: "POST",
    headers: { ...headers, "Content-Type": type },
    body,
  });
  if (!res.ok) throw new Error(`Nahrání ${name}: ${res.status} ${await res.text()}`);
  return res.json();
}

// Adresa souboru pro aktualizaci: kopie instalačky pod jiným názvem (viz updateCopyName).
// Když se kopie nepovede, aktualizace stáhnou původní soubor; jde jen o statistiky.
const urls = new Map();
async function updateUrl(asset) {
  const copy = updateCopyName(asset.name);
  if (!copy || process.env.DRY_RUN) return asset.browser_download_url;
  if (!urls.has(asset.name)) {
    let url = asset.browser_download_url;
    try {
      const res = await api(`/releases/assets/${asset.id}`, { headers: { Accept: "application/octet-stream" } });
      const data = Buffer.from(await res.arrayBuffer());
      if (data.length !== asset.size) throw new Error(`staženo ${data.length} z ${asset.size} bajtů`);
      await remove(copy);
      const uploaded = await upload(copy, "application/octet-stream", data);
      if (uploaded.name !== copy || uploaded.size !== asset.size || uploaded.state !== "uploaded")
        throw new Error(`nahráno jako ${uploaded.name}, ${uploaded.size} bajtů, ${uploaded.state}`);
      // stejný obsah = platí i podpis původního souboru
      if (asset.digest && uploaded.digest && asset.digest !== uploaded.digest) throw new Error("jiný otisk než původní soubor");
      url = uploaded.browser_download_url;
    } catch (e) {
      console.log(`::warning::Kopie ${copy} pro aktualizace se nepovedla, použije se původní soubor: ${e.message}`);
    }
    urls.set(asset.name, url);
  }
  return urls.get(asset.name);
}

// Který soubor dostane která instalace: updater-platforms.mjs (s testem).
const platforms = {};
const filesJson = process.env.FILES_JSON;
const domainFiles = filesJson && existsSync(filesJson) ? JSON.parse(readFileSync(filesJson, "utf8")) : null;
const domainUrls = {};
for (const [key, name] of Object.entries(pickAssets(release.assets.map((a) => a.name), wanted))) {
  const asset = release.assets.find((a) => a.name === name);
  const sig = release.assets.find((a) => a.name === `${name}.sig`);
  if (!sig) {
    console.log(`${key}: chybí podpis, vynechávám`);
    continue;
  }
  const signature = await (await api(`/releases/assets/${sig.id}`, { headers: { Accept: "application/octet-stream" } })).text();
  platforms[key] = { signature, url: await updateUrl(asset) };
  const url = domainUpdateUrl(domainFiles, name, wanted);
  if (url) domainUrls[key] = url;
}
if (!Object.keys(platforms).length) throw new Error("Žádné podepsané soubory");

// Do okna aktualizace jen seznam novinek z poznámek k vydání (bez technických řádků).
function notesFor(release) {
  const news = (release.body ?? "").split("\n").filter((l) => /^\s*- /.test(l)).map((l) => l.trim().replace(/ \(#\d+\)$/, ""));
  return news.length ? news.join("\n") : release.name ?? "";
}

const versioned = wanted ? [null, wanted] : release.assets.map((a) => a.name.match(/_(\d+\.\d+\.\d+[^_]*)_/)).find(Boolean);
if (!versioned) throw new Error("Číslo verze nenalezeno v názvech souborů");
const info = { version: versioned[1], notes: notesFor(release), pub_date: new Date().toISOString() };
const text = (platforms) => JSON.stringify({ ...info, platforms }, null, 2);
const json = text(
  Object.fromEntries(Object.entries(platforms).map(([key, p]) => [key, { ...p, url: domainUrls[key] ?? p.url }])),
);
if (process.env.DOMAIN_JSON) writeFileSync(process.env.DOMAIN_JSON, text(platforms));

if (process.env.DRY_RUN) {
  console.log(json);
  process.exit(0);
}
// Totéž ještě jako latest-half-hourly.json: na ten se program ptá každou půlhodinu během práce
// (starší verze každou hodinu na latest-hourly.json), takže počet stažení latest.json dál odpovídá počtu spuštění (statistiky stahování).
for (const name of ["latest.json", "latest-hourly.json", "latest-half-hourly.json"]) {
  await remove(name);
  await upload(name, "application/json", json);
}
console.log(json);
