// Který soubor vydání dostane která instalace při aktualizaci (klíče pluginu Tauri updater).
// Klíč se způsobem instalace (…-deb, …-rpm) plugin updater hledá dřív než obecný: bez něj
// by instalace z .deb nebo .rpm stáhla AppImage a aktualizace by selhala.
// Windows: 64bitový program se ptá na windows-x86_64, 32bitový na windows-i686. Vzory musí
// rozlišit _x64 a _x86, jinak by 64bitové instalace mohly dostat 32bitovou verzi (hlídá test).
export const PLATFORMS = {
  "darwin-aarch64": /_aarch64\.app\.tar\.gz$/,
  "darwin-x86_64": /_x64\.app\.tar\.gz$/,
  "linux-x86_64": /\.AppImage$/,
  "linux-x86_64-appimage": /\.AppImage$/,
  "linux-x86_64-deb": /_amd64\.deb$/,
  "linux-x86_64-rpm": /\.x86_64\.rpm$/,
  "windows-x86_64": /_x64-setup\.exe$/,
  "windows-i686": /_x86-setup\.exe$/,
};

/**
 * Kopie instalačky, kterou stahují jen aktualizace (nahrává ji latest-json.mjs). Obsah i podpis
 * jsou stejné, jiný název je jen kvůli statistikám: GitHub počítá stažení podle souborů, takže se
 * nové instalace z webu dají odlišit od aktualizací. Zbytek názvu i přípona zůstávají (program
 * podle přípony hlídá druh balíčku) a v seznamu souborů vydání je kopie až na konci.
 */
export const UPDATE_PREFIX = "update_";

/** Název kopie pro aktualizace; macOS má pro aktualizace vlastní soubor (.app.tar.gz), kopii nepotřebuje. */
export function updateCopyName(name) {
  return name.endsWith(".app.tar.gz") ? null : UPDATE_PREFIX + name;
}

/**
 * Adresa souboru pro aktualizaci na vlastní doméně, když je v seznamu ověřených souborů téže verze
 * (files-cloudflare.sh), jinak null. Složka „aktualizace“ vydává tytéž soubory jako „verze“, jen se počítá zvlášť.
 */
export function domainUpdateUrl(files, name, version) {
  if (!files || files.version !== version) return null;
  return files.files.find((f) => f.name === name)?.url.replace("/verze/", "/aktualizace/") ?? null;
}

/** Soubor vydání (název) pro každý klíč; `version` omezí výběr na soubory této verze. */
export function pickAssets(names, version) {
  // .rpm má verzi mezi pomlčkami (Atavia.2-2.0.172-1.x86_64.rpm), ostatní mezi podtržítky.
  const ofVersion = (name) => !version || name.includes(`_${version}_`) || name.includes(`-${version}-`);
  const picked = {};
  for (const [key, test] of Object.entries(PLATFORMS)) {
    const name = names.find((n) => !n.startsWith(UPDATE_PREFIX) && test.test(n) && ofVersion(n));
    if (name) picked[key] = name;
  }
  return picked;
}
