// Testy výběru nejnovější aktualizace (spouští CI: node --test "app/src/**/*.test.mjs").
import { test } from "node:test";
import assert from "node:assert/strict";
import { installNewest, isMissing, isNewer, newerOffer } from "./latest.ts";

/** Nabídka, jejíž stažení selže s 404, když je verze v `gone`. */
function offer(version, gone, log) {
  return {
    version,
    async downloadAndInstall() {
      log.push(version);
      if (gone.has(version)) throw new Error("Download request failed with status: 404 Not Found");
    },
  };
}

test("porovnání verzí", () => {
  assert.ok(isNewer("2.0.170", "2.0.169"));
  assert.ok(isNewer("2.1.0", "2.0.199"));
  assert.ok(!isNewer("2.0.169", "2.0.169"));
  assert.ok(!isNewer("2.0.9", "2.0.10"));
  assert.ok(isMissing("Download request failed with status: 404 Not Found"));
  assert.ok(!isMissing("signature verification failed"));
});

test("hodinová kontrola nahradí nabídku jen novější verzí", () => {
  const log = [];
  const a = offer("2.0.169", new Set(), log);
  const b = offer("2.0.172", new Set(), log);
  assert.equal(newerOffer(null, a), a);
  assert.equal(newerOffer(a, b), b);
  assert.equal(newerOffer(b, a), null);
  assert.equal(newerOffer(b, offer("2.0.172", new Set(), log)), null);
  assert.equal(newerOffer(a, null), null);
});

test("před instalací se znovu zjistí nejnovější verze", async () => {
  const log = [];
  const gone = new Set(["2.0.169"]);
  const known = offer("2.0.169", gone, log);
  const done = await installNewest(known, async () => offer("2.0.175", gone, log));
  assert.equal(done.version, "2.0.175");
  assert.deepEqual(log, ["2.0.175"]);
});

test("bez připojení se nainstaluje známá nabídka", async () => {
  const log = [];
  const known = offer("2.0.169", new Set(), log);
  const done = await installNewest(known, async () => {
    throw new Error("offline");
  });
  assert.equal(done.version, "2.0.169");
  assert.deepEqual(log, ["2.0.169"]);
});

test("po chybě 404 se zeptá znovu a stáhne nejnovější", async () => {
  const log = [];
  const gone = new Set(["2.0.175"]);
  const answers = [offer("2.0.175", gone, log), offer("2.0.176", gone, log)];
  const done = await installNewest(null, async () => answers.shift() ?? null);
  assert.equal(done.version, "2.0.176");
  assert.deepEqual(log, ["2.0.175", "2.0.176"]);
});

test("jiná chyba než 404 se nezkouší znovu", async () => {
  const log = [];
  const known = {
    version: "2.0.170",
    async downloadAndInstall() {
      log.push("x");
      throw new Error("signature verification failed");
    },
  };
  await assert.rejects(installNewest(known, async () => null), /signature/);
  assert.deepEqual(log, ["x"]);
});
