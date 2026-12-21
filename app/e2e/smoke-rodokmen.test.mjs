// Průchod celým programem nad vygenerovaným rodokmenem, část 2: nabídky Rodokmen a Tisk a export.
// Každá funkce z nabídek (i z podnabídek) se otevře a zavře; po každém kroku nesmí
// v okně zůstat chyba skriptu ani hláška o chybě. Ostatní části viz smoke.test.mjs.
import { test } from "node:test";
import { assert, useApp } from "./helpers.mjs";
import { finish, openGenerated, walkMenus } from "./smoke-common.mjs";

useApp();

test("nabídky Rodokmen a Tisk a export nad vygenerovaným rodokmenem bez chyby", { timeout: 300000 }, async () => {
  await openGenerated();
  assert.deepEqual(await walkMenus(["Rodokmen", "Tisk a export"]), []);
  await finish();
});
