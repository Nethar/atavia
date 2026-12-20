// Sestaví latest.json pro Tauri updater z podepsaných souborů jednoho vydání a nahraje ho k němu.
// Běží až po všech sestaveních: souběžné nahrávání latest.json z jednotlivých jobů se navzájem přepisovalo.
// Použití: node latest-json.mjs <tag> [verze]   (proměnné GITHUB_TOKEN a GITHUB_REPOSITORY; DRY_RUN=1 jen vypíše)
// S verzí bere jen soubory této verze: ve vydání můžou být ještě soubory předchozí verze,
// které se smažou až po zápisu latest.json.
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

// Klíč se způsobem instalace (…-deb, …-rpm) plugin updater hledá dřív než obecný: bez něj
// by instalace z .deb nebo .rpm stáhla AppImage a aktualizace by selhala.
const PLATFORMS = {
  "darwin-aarch64": /_aarch64\.app\.tar\.gz$/,
  "darwin-x86_64": /_x64\.app\.tar\.gz$/,
  "linux-x86_64": /\.AppImage$/,
  "linux-x86_64-appimage": /\.AppImage$/,
  "linux-x86_64-deb": /_amd64\.deb$/,
  "linux-x86_64-rpm": /\.x86_64\.rpm$/,
  "windows-x86_64": /-setup\.exe$/,
};

// .rpm má verzi mezi pomlčkami (Atavia.2-2.0.172-1.x86_64.rpm), ostatní mezi podtržítky.
const ofVersion = (name) => !wanted || name.includes(`_${wanted}_`) || name.includes(`-${wanted}-`);
const platforms = {};
for (const [key, test] of Object.entries(PLATFORMS)) {
  const asset = release.assets.find((a) => test.test(a.name) && ofVersion(a.name));
  const sig = asset && release.assets.find((a) => a.name === `${asset.name}.sig`);
  if (!sig) {
    console.log(`${key}: chybí soubor nebo podpis, vynechávám`);
    continue;
  }
  const signature = await (await api(`/releases/assets/${sig.id}`, { headers: { Accept: "application/octet-stream" } })).text();
  platforms[key] = { signature, url: asset.browser_download_url };
}
if (!Object.keys(platforms).length) throw new Error("Žádné podepsané soubory");

// Do okna aktualizace jen seznam novinek z poznámek k vydání (bez technických řádků).
function notesFor(release) {
  const news = (release.body ?? "").split("\n").filter((l) => /^\s*- /.test(l)).map((l) => l.trim().replace(/ \(#\d+\)$/, ""));
  return news.length ? news.join("\n") : release.name ?? "";
}

const versioned = wanted ? [null, wanted] : release.assets.map((a) => a.name.match(/_(\d+\.\d+\.\d+[^_]*)_/)).find(Boolean);
if (!versioned) throw new Error("Číslo verze nenalezeno v názvech souborů");
const json = JSON.stringify(
  { version: versioned[1], notes: notesFor(release), pub_date: new Date().toISOString(), platforms },
  null,
  2,
);

if (process.env.DRY_RUN) {
  console.log(json);
  process.exit(0);
}
// Totéž ještě jako latest-hourly.json: na ten se program ptá každou hodinu během práce,
// takže počet stažení latest.json dál odpovídá počtu spuštění (statistiky stahování).
const upload = release.upload_url.replace(/\{.*\}$/, "");
for (const name of ["latest.json", "latest-hourly.json"]) {
  for (const old of release.assets.filter((a) => a.name === name)) {
    await api(`/releases/assets/${old.id}`, { method: "DELETE" });
  }
  const res = await fetch(`${upload}?name=${name}`, {
    method: "POST",
    headers: { ...headers, "Content-Type": "application/json" },
    body: json,
  });
  if (!res.ok) throw new Error(`Nahrání ${name}: ${res.status} ${await res.text()}`);
}
console.log(json);
