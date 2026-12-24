// Rozšifrování zaheslovaného webu bez pomoci prohlížeče (stránky na http): výsledek musí být
// stejný jako u ověřené knihovny (node:crypto, node:zlib).
import { test } from "node:test";
import assert from "node:assert/strict";
import crypto from "node:crypto";
import fs from "node:fs";
import vm from "node:vm";
import zlib from "node:zlib";

const source = fs.readFileSync(
  new URL("../../../../../crates/atavia-core/src/web/site/assets/lock-crypto.js", import.meta.url), "utf8");
const lock = vm.runInThisContext(`${source};LOCK_CRYPTO`);

/** Neměnná „náhodná“ data. */
const bytes = (n, seed = "a") => crypto.createHash("shake256", { outputLength: n }).update(seed).digest();

test("Klíč z hesla (PBKDF2-HMAC-SHA256)", async () => {
  for (const [password, rounds] of [["heslo", 1], ["příliš žluťoučký kůň", 25000], ["x".repeat(90), 3]]) {
    const pass = Buffer.from(password), salt = bytes(16);
    assert.deepEqual(Buffer.from(await lock.pbkdf2(pass, salt, rounds)), crypto.pbkdf2Sync(pass, salt, rounds, 32, "sha256"));
  }
});

test("Rozšifrování a ověření (AES-256-GCM)", () => {
  const key = bytes(32, "klíč"), nonce = bytes(12, "nonce"), extra = Buffer.from("0011223344556677/12");
  for (const n of [0, 1, 15, 16, 17, 100000]) {
    const data = bytes(n || 1).subarray(0, n);
    const cipher = crypto.createCipheriv("aes-256-gcm", key, nonce).setAAD(extra);
    const sealed = Buffer.concat([cipher.update(data), cipher.final(), cipher.getAuthTag()]);
    assert.deepEqual(Buffer.from(lock.gcmOpen(key, nonce, sealed, extra)), data);
    assert.equal(lock.gcmOpen(bytes(32, "jiný"), nonce, sealed, extra), null);
    assert.equal(lock.gcmOpen(key, nonce, sealed, Buffer.from("jiný balík")), null);
    sealed[0] ^= 1;
    assert.equal(lock.gcmOpen(key, nonce, sealed, extra), null);
  }
});

test("Rozbalení textu (deflate)", () => {
  const text = Buffer.from(source.repeat(5));
  const mixed = Buffer.concat([text, bytes(70000)]);
  for (const options of [{}, { level: 0 }, { level: 9 }, { strategy: zlib.constants.Z_FIXED }]) {
    for (const data of [text, mixed, Buffer.from("a")]) {
      assert.deepEqual(Buffer.from(lock.inflate(zlib.deflateRawSync(data, options), data.length)), data);
    }
  }
});
