import { test } from "node:test";
import assert from "node:assert/strict";
import { moveAll, movePath } from "./move.ts";

test("flash disk dostal jiné písmeno", () => {
  const [from, to] = ["E:\\Atavia 2", "F:\\Atavia 2"];
  assert.equal(movePath("E:\\Atavia 2\\Rodokmeny\\Novákovi.atavia", from, to), "F:\\Atavia 2\\Rodokmeny\\Novákovi.atavia");
  assert.equal(movePath("E:\\Rodina\\Novákovi.atavia", from, to), "F:\\Rodina\\Novákovi.atavia");
  assert.equal(movePath("C:\\Users\\x\\Novákovi.atavia", from, to), "C:\\Users\\x\\Novákovi.atavia");
});

test("složka programu zkopírovaná jinam", () => {
  const [from, to] = ["C:\\Programy\\Atavia 2", "E:\\Atavia 2"];
  assert.equal(movePath("C:\\Programy\\Atavia 2\\Rodokmeny\\a.atavia", from, to), "E:\\Atavia 2\\Rodokmeny\\a.atavia");
  // soubory mimo složku programu zůstaly na původním místě
  assert.equal(movePath("C:\\Rodina\\a.atavia", from, to), "C:\\Rodina\\a.atavia");
  assert.equal(movePath("C:\\Programy\\Atavia 2 stará\\a.atavia", from, to), "C:\\Programy\\Atavia 2 stará\\a.atavia");
});

test("cesty v uloženém nastavení", () => {
  const [from, to] = ["E:\\Atavia 2", "F:\\Atavia 2"];
  assert.deepEqual(moveAll([{ path: "E:\\a.atavia", name: "Rod" }], from, to), [{ path: "F:\\a.atavia", name: "Rod" }]);
  assert.deepEqual(moveAll({ "E:\\a.atavia": "E:\\Záloha" }, from, to), { "F:\\a.atavia": "F:\\Záloha" });
});
