// Soubory pro macOS sestavené na vlastním Macu, které pak převezme workflow Vydání (nightly.yml).
//
//   node .github/scripts/mac-release.mjs              sestaví obě varianty, podepíše je a připraví pro Vydání
//   node .github/scripts/mac-release.mjs --nanecisto  totéž, jen se nic nenahraje
//   node .github/scripts/mac-release.mjs --heslo      znovu se zeptá na heslo k podpisovému klíči
//
// Pouští se současně s Vydáním nebo před ním, až je v main všechno, co má vyjít. Staví poslední stav
// main ve vlastní kopii (rozdělaná práce v repozitáři nevadí) a pod číslem, které verze dostane při vydání.
// Hotové soubory čekají v konceptu vydání „Soubory pro macOS“, který vidí jen správce. Vydání je vezme, jen když jsou
// ze stejného zdrojového kódu a mají platný podpis; jinak si macOS sestaví samo.
// Klíč zůstává na Macu (~/.tauri), heslo v Klíčence; nikam se neposílají.
//
// Ve workflow (GITHUB_TOKEN, GITHUB_REPOSITORY):
//   node .github/scripts/mac-release.mjs take <složka>   počká na rozdělané, ověří a stáhne; ready=true/false
//   node .github/scripts/mac-release.mjs clean           smaže koncept po vydání
import { execFileSync, spawn, spawnSync } from "node:child_process";
import { createHash, createPublicKey, verify } from "node:crypto";
import { appendFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

/** Podle názvu se koncept hledá: značku (tag) konceptu GitHub při úpravě popisu zahodí. */
const TITLE = "Soubory pro macOS";
const TARGETS = { "aarch64-apple-darwin": "aarch64", "x86_64-apple-darwin": "x64" };
/** Po téhle době od začátku se na nedokončené sestavení přestane čekat. */
const PATIENCE = 45 * 60_000;
const KEYCHAIN = ["-a", "atavia", "-s", "Atavia podpis aktualizaci"];

const say = (text) => console.log(`\n▸ ${text}`);
const sha256 = (data) => createHash("sha256").update(data).digest("hex");
const git = (cwd, ...args) => execFileSync("git", args, { cwd, encoding: "utf8", maxBuffer: 1 << 28 }).trim();
const configOf = (root) => JSON.parse(readFileSync(join(root, "app/src-tauri/tauri.conf.json"), "utf8"));

/** Otisk zdrojového kódu programu i s číslem verze: stejný otisk = stejný program. */
export function sourceOf(root) {
  const paths = ["app", "crates", "Cargo.toml", "Cargo.lock"];
  git(root, "add", "-A", "--", ...paths);
  return sha256(git(root, "ls-files", "-s", "--", ...paths, ":!*.md"));
}

/** Názvy, pod kterými soubory patří do vydání: { dmg, app, sig }. */
export function namesOf(version, arch) {
  const app = `Atavia.2_${version}_${arch}.app.tar.gz`;
  return { dmg: `Atavia.2_${version}_${arch}.dmg`, app, sig: `${app}.sig` };
}

/** Ověří podpis aktualizace (minisign, obojí v base64 jako v tauri.conf.json a v souboru .sig). */
export function signatureFits(data, sig, pubkey) {
  try {
    const line = (text, i) => Buffer.from(Buffer.from(text, "base64").toString().split("\n")[i].trim(), "base64");
    const key = line(pubkey, 1); // „Ed“, číslo klíče (8 B), klíč (32 B)
    const s = line(sig, 1); // „ED“ (podepsaný otisk) nebo „Ed“, číslo klíče, podpis (64 B)
    if (key.length !== 42 || s.length !== 74 || !key.subarray(2, 10).equals(s.subarray(2, 10))) return false;
    const der = Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), key.subarray(10)]);
    const signed = s.subarray(0, 2).toString() === "ED" ? createHash("blake2b512").update(data).digest() : data;
    return verify(null, signed, createPublicKey({ key: der, format: "der", type: "spki" }), s.subarray(10));
  } catch {
    return false;
  }
}

/** Koncept vydání s připravenými soubory. Stav je v jeho popisu (jeden zápis, žádný mezistav), soubory jsou přílohy. */
export function draft({ repo, token, api = process.env.GITHUB_API_URL || "https://api.github.com" }) {
  const headers = { Authorization: `Bearer ${token}`, "X-GitHub-Api-Version": "2022-11-28" };
  const call = async (url, init = {}) => {
    const res = await fetch(url.startsWith("http") ? url : `${api}/repos/${repo}${url}`, {
      ...init,
      headers: { ...headers, ...init.headers },
    });
    if (!res.ok) throw new Error(`GitHub ${init.method ?? "GET"} ${url}: ${res.status} ${await res.text()}`);
    return res;
  };
  const json = (method, value) => ({ method, body: JSON.stringify(value), headers: { "Content-Type": "application/json" } });
  const find = async () =>
    (await (await call("/releases?per_page=50")).json()).filter((r) => r.draft && r.name === TITLE);
  return {
    async clean() {
      for (const r of await find()) await call(`/releases/${r.id}`, { method: "DELETE" });
    },
    /** Založí koncept se stavem; vrátí { set(stav), upload(název, data) }. */
    async create(state) {
      const text = (s) => ({ body: JSON.stringify(s) });
      const r = await (
        await call("/releases", json("POST", { tag_name: "mac", name: TITLE, draft: true, ...text(state) }))
      ).json();
      const uploads = r.upload_url.replace(/\{.*\}$/, "");
      return {
        set: (s) => call(`/releases/${r.id}`, json("PATCH", text(s))),
        upload: (name, data) =>
          call(`${uploads}?name=${encodeURIComponent(name)}`, {
            method: "POST",
            body: data,
            headers: { "Content-Type": "application/octet-stream" },
          }),
      };
    },
    /** { state, read(název) } nebo null. */
    async read() {
      const [r] = await find();
      if (!r) return null;
      let state = null;
      try {
        state = JSON.parse(r.body);
      } catch {
        return null;
      }
      return {
        state,
        read: async (name) => {
          const asset = r.assets.find((a) => a.name === name);
          if (!asset) throw new Error(`chybí ${name}`);
          const res = await call(`/releases/assets/${asset.id}`, { headers: { Accept: "application/octet-stream" } });
          return Buffer.from(await res.arrayBuffer());
        },
      };
    },
  };
}

/** Převezme připravené soubory do složky `dir`. Vrátí null, nebo důvod, proč to nejde. */
export async function take({ store, version, source, pubkey, dir, pause = 30_000, now = Date.now }) {
  for (let told = false; ; ) {
    const found = await store.read();
    if (!found) return "nejsou připravené";
    const { state } = found;
    if (state.version !== version) return `jsou pro verzi ${state.version}`;
    if (state.source !== source) return "jsou z jiného stavu programu";
    if (state.state === "failed") return "sestavení na Macu se nepovedlo";
    if (state.state === "done") {
      mkdirSync(dir, { recursive: true });
      for (const arch of Object.values(TARGETS)) {
        const names = namesOf(version, arch);
        const data = {};
        for (const [kind, name] of Object.entries(names)) {
          data[kind] = await found.read(name);
          if (!state.files?.[name] || sha256(data[kind]) !== state.files[name]) return `${name} nesouhlasí s otiskem`;
        }
        if (!signatureFits(data.app, data.sig.toString(), pubkey)) return `${names.app} nemá platný podpis`;
        for (const [kind, name] of Object.entries(names)) writeFileSync(join(dir, name), data[kind]);
      }
      return null;
    }
    if (now() - Date.parse(state.started) > PATIENCE) return "sestavení na Macu se nedočkalo konce";
    if (!told) console.log("Na Macu se ještě sestavuje, čeká se.");
    told = true;
    await new Promise((r) => setTimeout(r, pause));
  }
}

// --- na Macu ---

class Stop extends Error {}

function run(cmd, args, options = {}) {
  const res = spawnSync(cmd, args, { stdio: "inherit", ...options });
  if (res.signal) throw new Stop("Přerušeno.");
  if (res.error || res.status !== 0) throw new Stop(`Nepovedlo se: ${cmd} ${args.join(" ")}`);
}

/** Podpisový klíč: ten, k němuž vedle leží veřejný klíč programu (.pub). */
export function findKey(dir, pubkey) {
  const keys = existsSync(dir) ? readdirSync(dir).filter((f) => f.endsWith(".key")) : [];
  const fits = keys.find((k) => existsSync(join(dir, `${k}.pub`)) && readFileSync(join(dir, `${k}.pub`), "utf8").trim() === pubkey);
  const key = fits ?? (keys.length === 1 ? keys[0] : null);
  return key && join(dir, key);
}

function password(ask) {
  const read = () => spawnSync("security", ["find-generic-password", ...KEYCHAIN, "-w"], { encoding: "utf8" });
  let found = read();
  if (ask || found.status !== 0) {
    say("Heslo k podpisovému klíči (uloží se do Klíčenky, příště se nezeptá). Při psaní se neukazuje, zadává se dvakrát:");
    run("security", ["add-generic-password", "-U", ...KEYCHAIN, "-w"]);
    found = read();
  }
  return found.stdout.replace(/\n$/, "");
}

/** Podepíše zkušební soubor: špatný klíč nebo heslo se pozná hned, ne až po sestavení. */
export function signingWorks(tauri, env, pubkey) {
  const dir = mkdtempSync(join(tmpdir(), "atavia-podpis-"));
  try {
    const file = join(dir, "zkouska");
    writeFileSync(file, "zkouška");
    spawnSync(tauri, ["signer", "sign", file], { env, stdio: "ignore" });
    return existsSync(`${file}.sig`) && signatureFits(readFileSync(file), readFileSync(`${file}.sig`, "utf8"), pubkey);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

/** Najde, co sestavení od času `since` vytvořilo: { název ve vydání: cesta }. */
export function built(targetDir, version, since) {
  const out = {};
  for (const [target, arch] of Object.entries(TARGETS)) {
    const bundle = join(targetDir, target, "release/bundle");
    const names = namesOf(version, arch);
    out[names.dmg] = join(bundle, "dmg", `Atavia 2_${version}_${arch}.dmg`);
    out[names.app] = join(bundle, "macos/Atavia 2.app.tar.gz");
    out[names.sig] = join(bundle, "macos/Atavia 2.app.tar.gz.sig");
  }
  for (const path of Object.values(out))
    if (!existsSync(path) || statSync(path).mtimeMs < since) throw new Stop(`Sestavení nevytvořilo ${path}`);
  return out;
}

async function onMac(args) {
  if (process.platform !== "darwin") throw new Stop("Skript se pouští na Macu.");
  const dry = args.includes("--nanecisto");
  const repoDir = git(fileURLToPath(new URL(".", import.meta.url)), "rev-parse", "--show-toplevel");
  const repo = "nethar/atavia";

  let token = null;
  if (!dry) {
    const gh = spawnSync("gh", ["auth", "token"], { encoding: "utf8" });
    if (gh.status !== 0)
      throw new Stop("K nahrání je potřeba přihlášení na GitHub. Stačí jednou:\n  brew install gh\n  gh auth login");
    token = gh.stdout.trim();
  }
  // Mac při sestavování neusne
  spawn("caffeinate", ["-i", "-w", String(process.pid)], { stdio: "ignore" }).on("error", () => {});

  // vlastní kopie posledního stavu main; zkompilované knihovny sdílí s repozitářem
  const work = join(homedir(), "Library/Caches/atavia-vydani");
  say("Stahuje se poslední stav main");
  run("git", ["fetch", "--quiet", "origin", "main"], { cwd: repoDir });
  run("git", ["worktree", "prune"], { cwd: repoDir });
  if (existsSync(join(work, ".git"))) {
    run("git", ["reset", "--quiet", "--hard"], { cwd: work });
    run("git", ["checkout", "--quiet", "--detach", "origin/main"], { cwd: work });
  } else run("git", ["worktree", "add", "--quiet", "--detach", work, "origin/main"], { cwd: repoDir });

  // číslo verze stejně jako job „version“ v nightly.yml
  if (!/^Verze .*\ngithub-actions\[bot\]$/.test(git(work, "log", "-1", "--format=%s%n%an"))) {
    const res = await fetch(`https://github.com/${repo}/releases/download/nightly/latest-hourly.json`);
    if (!res.ok) throw new Stop(`Číslo poslední vydané verze se nepodařilo zjistit (${res.status}).`);
    run("node", [".github/scripts/version.mjs", "bump", "--released", (await res.json()).version], { cwd: work, stdio: "ignore" });
  }
  const config = configOf(work);
  const { version } = config;
  const source = sourceOf(work);
  const pubkey = config.plugins.updater.pubkey;
  say(`Verze ${version}, ${git(work, "log", "-1", "--format=%h %s")}`);

  const app = join(work, "app");
  run("npm", ["ci", "--no-audit", "--no-fund"], { cwd: app });
  const tauri = join(app, "node_modules/.bin/tauri");
  const key = findKey(join(homedir(), ".tauri"), pubkey);
  if (!key) throw new Stop("Podpisový klíč ve složce ~/.tauri není.");
  const env = {
    ...process.env,
    CI: "true", // obraz disku vznikne stejně jako na GitHubu, bez otevírání oken Finderu
    CARGO_TARGET_DIR: join(repoDir, "target"),
    RUSTFLAGS: `--remap-path-prefix=${homedir()}=~`, // v programu nezůstanou cesty z tohoto Macu
    TAURI_SIGNING_PRIVATE_KEY: readFileSync(key, "utf8").trim(),
    TAURI_SIGNING_PRIVATE_KEY_PASSWORD: password(args.includes("--heslo")),
  };
  if (!signingWorks(tauri, env, pubkey))
    throw new Stop(`Klíč ${key} s uloženým heslem nepodepisuje. Heslo zadáte znovu s --heslo.`);

  const state = { state: "building", version, source, started: new Date().toISOString() };
  let box = null;
  if (!dry) {
    const store = draft({ repo, token });
    await store.clean();
    box = await store.create(state);
  }
  try {
    run("rustup", ["target", "add", ...Object.keys(TARGETS)], { cwd: work });
    const since = Date.now();
    for (const target of Object.keys(TARGETS)) {
      say(`Sestavuje se ${target === "aarch64-apple-darwin" ? "Apple Silicon" : "Intel"}`);
      const from = Date.now();
      run(tauri, ["build", "--target", target], { cwd: app, env });
      say(`Hotovo za ${((Date.now() - from) / 60_000).toFixed(1)} min`);
    }
    const files = {};
    const data = {};
    for (const [name, path] of Object.entries(built(env.CARGO_TARGET_DIR, version, since))) {
      data[name] = readFileSync(path);
      files[name] = sha256(data[name]);
    }
    for (const arch of Object.values(TARGETS)) {
      const names = namesOf(version, arch);
      if (!signatureFits(data[names.app], data[names.sig].toString(), pubkey)) throw new Stop(`${names.app} nemá platný podpis.`);
    }
    if (dry) {
      say(`Hotovo nanečisto: verze ${version} je sestavená a podepsaná, nic se nenahrálo.`);
      return;
    }
    say("Nahrává se");
    for (const [name, content] of Object.entries(data)) {
      await box.upload(name, content);
      console.log(`  ${name} (${(content.length / 1e6).toFixed(1)} MB)`);
    }
    await box.set({ ...state, state: "done", files });
    say(`Hotovo. Soubory pro macOS ${version} si Vydání převezme samo.`);
  } catch (e) {
    await box?.set({ ...state, state: "failed" }).catch(() => {});
    throw e;
  }
}

// --- spuštění ---

async function main([command, ...rest]) {
  if (command !== "take" && command !== "clean") return onMac([command, ...rest].filter(Boolean));
  const store = draft({ repo: process.env.GITHUB_REPOSITORY, token: process.env.GITHUB_TOKEN });
  if (command === "clean") return store.clean();
  const root = process.cwd();
  const config = configOf(root);
  let reason;
  try {
    reason = await take({ store, version: config.version, source: sourceOf(root), pubkey: config.plugins.updater.pubkey, dir: rest[0] });
  } catch (e) {
    reason = e.message;
  }
  console.log(reason ? `::notice::Soubory pro macOS ${reason}, sestaví se tady.` : "::notice::Soubory pro macOS jsou připravené.");
  appendFileSync(process.env.GITHUB_OUTPUT, `ready=${!reason}\n`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  // Ctrl+C přeruší sestavení; skript doběhne a stav zapíše jako nepovedený
  if (process.argv[2] !== "take") process.on("SIGINT", () => {});
  main(process.argv.slice(2)).catch((e) => {
    console.error(`\n✗ ${e instanceof Stop ? e.message : e.stack}`);
    process.exit(1);
  });
}
