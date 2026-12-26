// Čtení souřadnic v různých zápisech.
import { test } from "node:test";
import assert from "node:assert/strict";
import { parseCoords } from "./coords.ts";

const near = (text, lat, lon) => {
  const c = parseCoords(text);
  assert.ok(c && Math.abs(c.lat - lat) < 1e-4 && Math.abs(c.lon - lon) < 1e-4, `${text}: ${JSON.stringify(c)}`);
};

test("desetinný zápis s písmeny světových stran, jak ho kopírují mapy.com", () => {
  near("49.8814361N, 16.4130944E", 49.88144, 16.41309);
  near("49.8814361N 16.4130944E", 49.88144, 16.41309);
  near("N 49.8814361, E 16.4130944", 49.88144, 16.41309);
  near("49,8814361N, 16,4130944E", 49.88144, 16.41309);
  near("33.45S, 70.66W", -33.45, -70.66);
  near("33.45j, 70.66z", -33.45, -70.66);
});

test("dosavadní zápisy", () => {
  near("49.8347, 18.282", 49.8347, 18.282);
  near("49,8347 18,282", 49.8347, 18.282);
  near("-33.45, -70.66", -33.45, -70.66);
  near("49°52'53.170\"N, 16°24'47.140\"E", 49.88144, 16.41309);
  near("N 49°52.88617', E 16°24.78567'", 49.88144, 16.41309);
});

test("co souřadnice není", () => {
  for (const t of ["", "Brzegi 4", "49.88N", "99.1N, 16.4E", "49.8N, 16.4N"]) assert.equal(parseCoords(t), null, t);
});
