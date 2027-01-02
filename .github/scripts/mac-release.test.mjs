import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash, generateKeyPairSync, randomBytes, sign } from "node:crypto";
import { mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { draft, findKey, namesOf, signatureFits, sourceOf, take } from "./mac-release.mjs";

const { privateKey, publicKey } = generateKeyPairSync("ed25519");
const id = randomBytes(8);
const wrap = (...parts) => Buffer.from(`untrusted comment: x\n${Buffer.concat(parts).toString("base64")}\n`).toString("base64");
const pubkey = wrap(Buffer.from("Ed"), id, publicKey.export({ format: "der", type: "spki" }).subarray(12));
const signed = (data) => wrap(Buffer.from("ED"), id, sign(null, createHash("blake2b512").update(data).digest(), privateKey));
const sha = (d) => createHash("sha256").update(d).digest("hex");
const temp = (t) => {
  const dir = mkdtempSync(join(tmpdir(), "mac-release-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  return dir;
};

/** GitHub v paměti: vydání a jejich přílohy. */
async function fakeGitHub(t) {
  const releases = [{ id: 1, tag_name: "nightly", draft: false, body: "", assets: [] }];
  const assets = new Map();
  let next = 10;
  const server = createServer(async (req, res) => {
    const chunks = [];
    for await (const c of req) chunks.push(c);
    const body = Buffer.concat(chunks);
    const url = new URL(req.url, "http://x");
    const key = Number(url.pathname.split("/").pop());
    const reply = (v) => res.end(JSON.stringify(v));
    const release = releases.find((r) => r.id === key);
    if (url.pathname.startsWith("/upload/")) {
      const asset = { id: next++, name: url.searchParams.get("name") };
      assets.set(asset.id, body);
      release.assets.push(asset);
      return reply(asset);
    }
    if (url.pathname.includes("/assets/")) return res.end(assets.get(key));
    if (req.method === "GET") return reply(releases);
    if (req.method === "DELETE") releases.splice(releases.indexOf(release), 1);
    if (req.method === "PATCH") Object.assign(release, { tag_name: "untagged-1" }, JSON.parse(body));
    if (req.method !== "POST") return res.end();
    const r = { id: next++, assets: [], ...JSON.parse(body) };
    r.upload_url = `http://localhost:${server.address().port}/upload/${r.id}{?name,label}`;
    releases.push(r);
    reply(r);
  });
  await new Promise((r) => server.listen(0, r));
  t.after(() => server.close());
  return { releases, store: draft({ repo: "a/b", token: "t", api: `http://localhost:${server.address().port}` }) };
}

async function prepare(store, { version = "2.1.34", source = "s", change = {} } = {}) {
  const state = { state: "building", version, source, started: new Date().toISOString() };
  const box = await store.create(state);
  const files = {};
  for (const arch of ["aarch64", "x64"]) {
    const n = namesOf(version, arch);
    const app = Buffer.from(`app ${arch}`);
    for (const [name, data] of [[n.dmg, Buffer.from(`dmg ${arch}`)], [n.app, app], [n.sig, Buffer.from(signed(app))]]) {
      await box.upload(name, change[name] ?? data);
      files[name] = sha(change[name] ?? data);
    }
  }
  return { finish: () => box.set({ ...state, state: "done", files }), fail: () => box.set({ ...state, state: "failed" }) };
}

test("podpis sedí jen na svůj soubor a klíč", () => {
  const data = Buffer.from("obsah");
  assert.ok(signatureFits(data, signed(data), pubkey));
  assert.ok(!signatureFits(Buffer.from("jiný"), signed(data), pubkey));
  assert.ok(!signatureFits(data, "nesmysl", pubkey));
});

test("připravené soubory se převezmou a koncept se po vydání smaže", async (t) => {
  const { store, releases } = await fakeGitHub(t);
  const dir = temp(t);
  const ask = (more) => take({ store, version: "2.1.34", source: "s", pubkey, dir, pause: 5, ...more });
  assert.match(await ask(), /nejsou připravené/);
  const mac = await prepare(store);
  setTimeout(() => mac.finish(), 40); // Vydání na rozdělané počká
  assert.equal(await ask(), null);
  assert.equal(readdirSync(dir).length, 6);
  assert.match(await ask({ version: "2.1.35" }), /pro verzi 2\.1\.34/);
  assert.match(await ask({ source: "x" }), /z jiného stavu/);
  await store.clean();
  assert.deepEqual(releases.map((r) => r.tag_name), ["nightly"]);
});

test("nepovedené, zaseknuté ani cizí soubory se nepřevezmou", async (t) => {
  const { store } = await fakeGitHub(t);
  const dir = temp(t);
  const ask = (more) => take({ store, version: "2.1.34", source: "s", pubkey, dir, pause: 5, ...more });
  const mac = await prepare(store);
  assert.match(await ask({ now: () => Date.now() + 46 * 60_000 }), /nedočkalo/);
  await mac.fail();
  assert.match(await ask(), /nepovedlo/);
  await store.clean();
  await (await prepare(store, { change: { "Atavia.2_2.1.34_x64.app.tar.gz": Buffer.from("podvrh") } })).finish();
  assert.match(await ask(), /x64\.app\.tar\.gz nemá platný podpis/);
});

test("otisk se mění jen s programem", (t) => {
  const dir = temp(t);
  const git = (...a) => execFileSync("git", a, { cwd: dir, stdio: "ignore" });
  git("init");
  for (const d of ["app", "crates", "site"]) mkdirSync(join(dir, d));
  const write = (f, s) => writeFileSync(join(dir, f), s);
  for (const f of ["app/a", "crates/b", "Cargo.toml", "Cargo.lock", "site/c"]) write(f, "1");
  const first = sourceOf(dir);
  write("site/c", "2");
  write("app/README.md", "2");
  assert.equal(sourceOf(dir), first);
  write("app/a", "2");
  assert.notEqual(sourceOf(dir), first);
});

test("klíč se pozná podle veřejného klíče vedle něj", (t) => {
  const dir = temp(t);
  assert.equal(findKey(dir, "P"), null);
  for (const [f, s] of [["a.key", ""], ["a.key.pub", "jiný"], ["b.key", ""], ["b.key.pub", "P\n"]]) writeFileSync(join(dir, f), s);
  assert.equal(findKey(dir, "P"), join(dir, "b.key"));
});
