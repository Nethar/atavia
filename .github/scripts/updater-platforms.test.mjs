import { test } from "node:test";
import assert from "node:assert/strict";
import { domainUpdateUrl, pickAssets, updateCopyName } from "./updater-platforms.mjs";

const v = "2.1.11";
const names = [
  // přenosná verze se do aktualizací nesmí dostat, ani když je v seznamu první
  `Atavia.2_${v}_x64-portable.zip`,
  `Atavia.2_${v}_x86-setup.exe`,
  `Atavia.2_${v}_x86-setup.exe.sig`,
  `Atavia.2_${v}_x64-setup.exe`,
  `Atavia.2_${v}_x64-setup.exe.sig`,
  `Atavia.2_${v}_aarch64.app.tar.gz`,
  `Atavia.2_${v}_x64.app.tar.gz`,
  `Atavia.2_${v}_amd64.AppImage`,
  `Atavia.2_${v}_amd64.deb`,
  `Atavia.2-${v}-1.x86_64.rpm`,
  `Atavia.2_2.1.10_x64-setup.exe`,
];

test("64bitová a 32bitová Windows dostanou každá svou instalačku", () => {
  // pořadí v seznamu nehraje roli: 32bitová je schválně první
  const picked = pickAssets(names, v);
  assert.equal(picked["windows-x86_64"], `Atavia.2_${v}_x64-setup.exe`);
  assert.equal(picked["windows-i686"], `Atavia.2_${v}_x86-setup.exe`);
  assert.ok(!Object.values(picked).some((name) => name.endsWith(".zip")));
});

test("bez 32bitového sestavení se klíč windows-i686 vynechá", () => {
  const picked = pickAssets(names.filter((n) => !n.includes("_x86-")), v);
  assert.equal(picked["windows-x86_64"], `Atavia.2_${v}_x64-setup.exe`);
  assert.equal(picked["windows-i686"], undefined);
});

test("jen soubory zadané verze", () => {
  const picked = pickAssets(names, "2.1.10");
  assert.deepEqual(picked, { "windows-x86_64": "Atavia.2_2.1.10_x64-setup.exe" });
});

test("ostatní systémy", () => {
  const picked = pickAssets(names, v);
  assert.equal(picked["darwin-aarch64"], `Atavia.2_${v}_aarch64.app.tar.gz`);
  assert.equal(picked["darwin-x86_64"], `Atavia.2_${v}_x64.app.tar.gz`);
  assert.equal(picked["linux-x86_64-deb"], `Atavia.2_${v}_amd64.deb`);
  assert.equal(picked["linux-x86_64-rpm"], `Atavia.2-${v}-1.x86_64.rpm`);
});

test("kopie pro aktualizace: přípona zůstává a opakovaný běh vybere zase původní soubor", () => {
  assert.equal(updateCopyName(`Atavia.2_${v}_x64-setup.exe`), `update_Atavia.2_${v}_x64-setup.exe`);
  assert.equal(updateCopyName(`Atavia.2_${v}_amd64.deb`), `update_Atavia.2_${v}_amd64.deb`);
  assert.equal(updateCopyName(`Atavia.2_${v}_x64.app.tar.gz`), null);
  const copies = names.map(updateCopyName).filter(Boolean);
  assert.deepEqual(pickAssets([...copies, ...names], v), pickAssets(names, v));
});

test("aktualizace z vlastní domény jen pro ověřený soubor téže verze", () => {
  const name = `Atavia.2_${v}_amd64.deb`;
  const files = { version: v, files: [{ name, size: 1, url: `https://example.org/soubory/verze/${name}` }] };
  assert.equal(domainUpdateUrl(files, name, v), `https://example.org/soubory/aktualizace/${name}`);
  assert.equal(domainUpdateUrl(files, `Atavia.2_${v}_x64-setup.exe`, v), null);
  assert.equal(domainUpdateUrl(files, name, "2.1.12"), null);
  assert.equal(domainUpdateUrl(null, name, v), null);
});
