import { test } from "node:test";
import assert from "node:assert/strict";
import { CZECH_ARCHIVES, archiveGroups } from "./archives.ts";

test("archivy z rodokmenu jsou první, nejčastější nahoře, a v ostatních se neopakují", () => {
  const book = (repository, citations = 0) => ({ repository, citations });
  const { used, other } = archiveGroups([book("Farní archiv"), book("Zemský archiv v Opavě", 2), book(" Zemský archiv v Opavě "), book("")]);
  assert.deepEqual(used, [{ name: "Zemský archiv v Opavě", books: 2 }, { name: "Farní archiv", books: 1 }]);
  assert.equal(other.length, CZECH_ARCHIVES.length - 1);
  assert.ok(!other.some((a) => a.name === "Zemský archiv v Opavě"));
});
