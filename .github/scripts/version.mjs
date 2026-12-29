// Jedno číslo verze ve všech souborech (Cargo.toml, Cargo.lock, app/package.json,
// app/package-lock.json, tauri.conf.json).
// node .github/scripts/version.mjs                  vypíše verzi a ověří, že všude souhlasí
// node .github/scripts/version.mjs bump             zvýší poslední číslo (2.0.4 → 2.0.5)
// node .github/scripts/version.mjs bump --since <revize>
//                                                   totéž, jen ne když je x vyšší než v revizi (poslední
//                                                   vydaná verze): nové 2.1.0 z PR vyjde jako 2.1.0
//                                                   (automat v nightly.yml)
// node .github/scripts/version.mjs bump --released <verze>
//                                                   totéž, poslední vydaná verze je zadaná přímo
//                                                   (z latest.json vydání; prázdná = první vydání)
// node .github/scripts/version.mjs 2.1.0            nastaví novou verzi všude
// node .github/scripts/version.mjs --newer-than origin/main
//                                                   ověří, že verze je vyšší než v zadané revizi
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = new URL("../../", import.meta.url);
const paths = {
  cargo: "Cargo.toml",
  cargoLock: "Cargo.lock",
  pkg: "app/package.json",
  lock: "app/package-lock.json",
  tauri: "app/src-tauri/tauri.conf.json",
};
/** Velké novinky ukazované po aktualizaci. */
const newsFile = "app/src/lib/features/whats-new/items.ts";
const cargoRe = /(\[workspace\.package\][^[]*?\nversion\s*=\s*")([^"]+)(")/;
// balíčky workspace v Cargo.lock nemají řádek „source“ (ten mají jen závislosti z registru)
const workspaceMembers = ["atavia-core", "atavia"];
// \r?: na Windows převede checkout konce řádků na CRLF
const lockRe = (name) => new RegExp(`(\\r?\\nname = "${name}"\\r?\\nversion = ")([^"]+)(")`);
const semverRe = /^\d+\.\d+\.\d+(-(alpha|beta|rc)\.\d+)?$/;

const readFile = (p) => readFileSync(new URL(p, root), "utf8");
const writeFile = (p, text) => writeFileSync(new URL(p, root), text);

/** Verze ze všech souborů; `get` čte soubor (z disku nebo z gitu). */
function versions(get, strict = true) {
  const lock = JSON.parse(get(paths.lock));
  const cargoLock = get(paths.cargoLock);
  const v = {
    cargo: get(paths.cargo).match(cargoRe)?.[2],
    pkg: JSON.parse(get(paths.pkg)).version,
    lock: lock.version,
    lockRoot: lock.packages?.[""]?.version,
    tauri: JSON.parse(get(paths.tauri)).version,
  };
  for (const name of workspaceMembers) {
    const found = cargoLock.match(lockRe(name))?.[2];
    // starší větev může mít balíčky pod jiným názvem (přejmenování)
    if (strict || found !== undefined) v[`Cargo.lock ${name}`] = found;
  }
  return v;
}

function single(v) {
  const values = new Set(Object.values(v));
  if (values.size !== 1) {
    console.error("Čísla verzí se liší:", v);
    process.exit(1);
  }
  return [...values][0];
}

function set(next) {
  // Tauri (MSI) i updater chtějí semver; předběžná verze jen jako -alpha.N, -beta.N, -rc.N
  if (!semverRe.test(next)) {
    console.error(`Neplatná verze ${next}; použijte např. 2.0.5 nebo 2.1.0`);
    process.exit(1);
  }
  writeFile(paths.cargo, readFile(paths.cargo).replace(cargoRe, `$1${next}$3`));
  let cargoLock = readFile(paths.cargoLock);
  for (const name of workspaceMembers) cargoLock = cargoLock.replace(lockRe(name), `$1${next}$3`);
  writeFile(paths.cargoLock, cargoLock);
  for (const p of [paths.pkg, paths.lock, paths.tauri]) {
    const json = JSON.parse(readFile(p));
    json.version = next;
    if (json.packages?.[""]) json.packages[""].version = next;
    writeFile(p, JSON.stringify(json, null, 2) + "\n");
  }
  console.log(`Verze nastavena na ${next}.`);
}

/** Velkým novinkám čekajícím na vydání („next“ v items.ts) dá číslo vydávané verze. */
export function stampNews(source, version) {
  return source.replace(/^(\s*\{.*\bversion: )"next"/gm, `$1"${version}"`);
}

/** 2.0.4 → 2.0.5 (u předběžné verze 2.1.0-beta.1 → 2.1.0-beta.2) */
function bumped(version) {
  return version.replace(/(\d+)$/, (n) => String(Number(n) + 1));
}

/** Je `current` nová řada 2.x (x vyšší než ve vydané verzi `released`)? */
export function newMinor(current, released) {
  const minor = (v) => v.split("-")[0].split(".").slice(0, 2).join(".") + ".0";
  return compare(minor(current), minor(released)) > 0;
}

/** Porovnání podle semver (jen tvary, které připouští semverRe). */
export function compare(a, b) {
  const parse = (v) => {
    const [core, pre] = v.split("-");
    const nums = core.split(".").map(Number);
    return { nums, pre: pre ? pre.split(".") : null };
  };
  const x = parse(a);
  const y = parse(b);
  for (let i = 0; i < 3; i++) if (x.nums[i] !== y.nums[i]) return x.nums[i] - y.nums[i];
  if (!x.pre || !y.pre) return (x.pre ? -1 : 0) - (y.pre ? -1 : 0);
  const order = ["alpha", "beta", "rc"];
  if (x.pre[0] !== y.pre[0]) return order.indexOf(x.pre[0]) - order.indexOf(y.pre[0]);
  return Number(x.pre[1]) - Number(y.pre[1]);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2);
  if (args[0] === "--newer-than") {
    const ref = args[1];
    const current = single(versions(readFile));
    const base = single(
      versions((p) => execFileSync("git", ["show", `${ref}:${p}`], { cwd: fileURLToPath(root), encoding: "utf8" }), false),
    );
    if (compare(current, base) <= 0) {
      console.error(
        `Verze ${current} není vyšší než ${base} v ${ref}. node .github/scripts/version.mjs bump`,
      );
      process.exit(1);
    }
    console.log(`${base} → ${current}`);
  } else {
    if (args[0] === "bump" && args[1] === "--released") {
      const current = single(versions(readFile));
      const released = args[2] && semverRe.test(args[2]) ? args[2] : null;
      if (released && newMinor(current, released)) console.log(`Nové x: ${released} → ${current}, bez zvýšení.`);
      else set(bumped(current));
      if (existsSync(new URL(newsFile, root))) writeFile(newsFile, stampNews(readFile(newsFile), single(versions(readFile))));
    } else if (args[0] === "bump" && args[1] === "--since") {
      const current = single(versions(readFile));
      let released = null;
      try {
        released = single(
          versions((p) => execFileSync("git", ["show", `${args[2]}:${p}`], { cwd: fileURLToPath(root), encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }), false),
        );
      } catch {
        // revize neexistuje (první vydání): zvýší se jako obvykle
      }
      if (released && newMinor(current, released)) console.log(`Nové x: ${released} → ${current}, bez zvýšení.`);
      else set(bumped(current));
    } else if (args[0] === "bump") set(bumped(single(versions(readFile))));
    else if (args[0]) set(args[0]);
    console.log(single(versions(readFile)));
  }
}
