// Výběr fotek do Životního příběhu a jejich časy ve videu.
import { test } from "node:test";
import assert from "node:assert/strict";
import { lifeSchedule, MAX_PHOTOS, PHOTO_TIME, shownPhotos, togglePhoto } from "./photos.ts";

const all = Array.from({ length: 12 }, (_, k) => ({ id: k + 1, year: null, title: "" }));
const ids = (list) => list.map((p) => p.id);

test("bez výběru prvních osm, s výběrem jen vybrané v pořadí na kartě", () => {
  assert.deepEqual(ids(shownPhotos(all, null)), [1, 2, 3, 4, 5, 6, 7, 8]);
  assert.deepEqual(ids(shownPhotos(all, [11, 2])), [2, 11]);
  assert.deepEqual(shownPhotos(all, []), []);
  // fotka mezitím smazaná z rodokmenu se přeskočí
  assert.deepEqual(ids(shownPhotos(all, [2, 99])), [2]);
});

test("klik fotku přidá nebo odebere, devátou nepřidá", () => {
  assert.deepEqual(togglePhoto(all, null, 3), [1, 2, 4, 5, 6, 7, 8]);
  assert.deepEqual(togglePhoto(all, [1], 12), [1, 12]);
  assert.equal(togglePhoto(all, null, 12).length, MAX_PHOTOS);
  assert.ok(!togglePhoto(all, null, 12).includes(12));
});

test("fotky jdou po události ze své doby, každá zvlášť, a událost na ně počká", () => {
  const near = (a, b) => {
    assert.equal(a.length, b.length);
    a.forEach((x, k) => assert.ok(Math.abs(x - b[k]) < 1e-9, `${a} × ${b}`));
  };
  const s = lifeSchedule([1900, 1920, 1920, 1970], [1920, 1920, 1920, 1970], 2, 1);
  // fotky ze svatebního roku přijdou až po poslední události toho roku
  near(s.events, [1, 3, 5, 5.6 + 3 * PHOTO_TIME]);
  near(s.photos, [5.6, 5.6 + PHOTO_TIME, 5.6 + 2 * PHOTO_TIME, s.events[3] + 0.6]);
  near([s.end], [s.events[3] + 2]);
  // bez fotek jsou díly stejně dlouhé
  near(lifeSchedule([1900, 1970], [], 2, 1).events, [1, 3]);
});
