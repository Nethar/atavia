// node --test .github/scripts/download-stats.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";
import { aggregate, domainAssets, isPortable, kindOf, trimSeries, versionOf } from "./download-stats.mjs";

test("verze a druh podle názvu souboru", () => {
  assert.equal(versionOf("Ancestry.2_2.0.95_x64-setup.exe"), "2.0.95");
  assert.equal(versionOf("Ancestry.2-2.0.95-1.x86_64.rpm"), "2.0.95");
  assert.equal(versionOf("Ancestry.2_aarch64.app.tar.gz"), null);
  assert.equal(kindOf("Ancestry.2_2.0.95_x64-setup.exe"), "windows");
  assert.equal(kindOf("Ancestry.2_2.0.95_x64-setup.exe.sig"), null);
  assert.equal(kindOf("Atavia.2_2.1.20_x64-portable.zip"), "windows");
  assert.equal(versionOf("Atavia.2_2.1.20_x64-portable.zip"), "2.1.20");
  assert.equal(isPortable("Atavia.2_2.1.20_x64-portable.zip"), true);
  assert.equal(isPortable("Atavia.2_2.1.20_x64-setup.exe"), false);
  assert.equal(kindOf("Ancestry.2_aarch64.app.tar.gz"), "macUpdate");
  assert.equal(kindOf("Ancestry.2_2.0.95_amd64.AppImage"), "linux");
  assert.equal(kindOf("update_Atavia.2_2.1.27_x64-setup.exe"), "winUpdate");
  assert.equal(kindOf("update_Atavia.2_2.1.27_amd64.deb"), "linuxUpdate");
  assert.equal(versionOf("update_Atavia.2-2.1.27-1.x86_64.rpm"), "2.1.27");
  assert.equal(kindOf("latest.json"), "check");
  assert.equal(kindOf("latest-hourly.json"), "hourly");
  assert.equal(kindOf("latest-half-hourly.json"), "halfHourly");
});

test("přírůstky po dnech, znovu nahraný soubor a stav před prvním snímkem", () => {
  const exe = (id, c, v = "2.0.1", a = "2026-12-18T08:00:00Z") => ({ r: "nightly", id, n: `A_${v}_x64-setup.exe`, v, a, c });
  const stats = aggregate([
    // pořadí na vstupu nehraje roli
    { t: "2026-12-19T10:00:00Z", assets: [exe(1, 7), exe(2, 4, "2.0.2", "2026-12-19T09:00:00Z")] },
    { t: "2026-12-18T10:00:00Z", assets: [exe(1, 3), { r: "nightly", id: 9, n: "latest.json", v: "2.0.1", a: "2026-12-18T08:00:00Z", c: 50 }] },
    { t: "2026-12-18T20:00:00Z", assets: [exe(1, 5), { r: "nightly", id: 9, n: "latest.json", v: "2.0.1", a: "2026-12-18T08:00:00Z", c: 80 }, { r: "nightly", id: 10, n: "latest-hourly.json", v: "2.0.1", a: "2026-12-18T15:00:00Z", c: 12 }] },
    // soubor 2.0.2 smazán a nahrán znovu (nové id), počítá od nuly
    { t: "2026-12-20T10:00:00Z", assets: [exe(3, 1, "2.0.2", "2026-12-20T09:00:00Z")] },
  ]);
  const [v1, v2] = stats.versions;
  assert.equal(v1.version, "2.0.1");
  assert.equal(v1.total, 7);
  assert.equal(v1.before, 3);
  assert.deepEqual(v1.daily, { "2026-12-18": 2, "2026-12-19": 2 });
  assert.equal(v2.total, 5);
  assert.equal(v2.windows, 5);
  assert.deepEqual(v2.daily, { "2026-12-19": 4, "2026-12-20": 1 });
  assert.equal(v2.released, "2026-12-19T09:00:00Z");
  assert.deepEqual(stats.checks, { "2026-12-18": 30 });
  // hodinové kontroly se nepočítají do spuštění; soubor nahraný po prvním snímku počítá celý
  assert.deepEqual(stats.hourly, { "2026-12-18": 12 });
});

test("půlhodinové kontroly se sčítají s hodinovými jako půl hodiny", () => {
  const file = (id, n, c) => ({ r: "nightly", id, n, v: "2.2.0", a: "2026-12-30T08:00:00Z", c });
  const stats = aggregate([
    { t: "2026-12-30T07:00:00Z", assets: [] },
    { t: "2026-12-30T10:00:00Z", assets: [file(1, "latest-hourly.json", 4), file(2, "latest-half-hourly.json", 3)] },
  ]);
  assert.deepEqual(stats.hourly, { "2026-12-30": 5.5 });
  assert.deepEqual(stats.checks, {});
});

test("řada počtů drží jen první týden po vydání, poslední dva dny a poslední bod", () => {
  const series = [
    ["2026-01-01T10:00:00Z", 1],
    ["2026-01-05T10:00:00Z", 2],
    ["2026-01-20T10:00:00Z", 3], // nepotřebný
    ["2026-02-01T10:00:00Z", 4], // nepotřebný
    ["2026-03-01T10:00:00Z", 5], // poslední, zůstane
  ];
  assert.deepEqual(
    trimSeries(series, "2026-01-01T09:00:00Z", "2026-06-01T00:00:00Z").map(([, n]) => n),
    [1, 2, 5],
  );
  assert.deepEqual(
    trimSeries(series, "2026-01-01T09:00:00Z", "2026-02-02T00:00:00Z").map(([, n]) => n),
    [1, 2, 4, 5],
  );
});

test("aktualizace zvlášť od nových instalací; starší verze bez kopií se nerozlišují", () => {
  const file = (id, n, c, v) => ({ r: "nightly", id, n, v, a: "2026-12-27T08:00:00Z", c });
  const [old, split] = aggregate([
    { t: "2026-12-27T07:00:00Z", assets: [] },
    {
      t: "2026-12-27T10:00:00Z",
      assets: [
        file(1, "Atavia.2_2.1.26_x64-setup.exe", 9, "2.1.26"),
        file(2, "Atavia.2_2.1.27_x64-setup.exe", 3, "2.1.27"),
        file(3, "update_Atavia.2_2.1.27_x64-setup.exe", 20, "2.1.27"),
        file(4, "update_Atavia.2_2.1.27_amd64.deb", 2, "2.1.27"),
      ],
    },
  ]).versions;
  assert.equal(old.split, false);
  assert.equal(split.split, true);
  assert.deepEqual([split.windows, split.winUpdate, split.linuxUpdate, split.total], [3, 20, 2, 25]);
});

test("přenosná verze zvlášť, ale dál v součtu Windows; verze bez ní má null", () => {
  const file = (id, n, c, v) => ({ r: "nightly", id, n, v, a: "2026-12-27T08:00:00Z", c });
  const snap = (t, exe, zip) => ({
    t,
    assets: [
      file(1, "Atavia.2_2.1.19_x64-setup.exe", 9, "2.1.19"),
      file(2, "Atavia.2_2.1.28_x64-setup.exe", exe, "2.1.28"),
      file(3, "Atavia.2_2.1.28_x64-portable.zip", zip, "2.1.28"),
    ],
  });
  const at = (h) => `2026-12-27T${h}:00:00Z`;
  const [none, some] = aggregate([{ t: at("07"), assets: [] }, snap(at("10"), 5, 0), snap(at("13"), 8, 2)]).versions;
  assert.equal(none.portable, null);
  assert.deepEqual([some.portable, some.windows, some.total], [2, 10, 10]);
  assert.equal(aggregate([{ t: at("07"), assets: [] }, snap(at("10"), 5, 0)]).versions[1].portable, 0);
});

test("stažení z vlastní domény se přičtou a jsou i zvlášť", () => {
  const a = "2026-12-27T08:00:00Z";
  const n = "Atavia.2_2.1.28_x64-setup.exe";
  const web = (c) => domainAssets([{ n, a, c }, { n: `update_${n}`, a, c: 2 * c }, { n: "cizi.txt", a, c: 9 }]);
  const github = (c) => ({ r: "nightly", id: 1, n, v: "2.1.28", a, c });
  const at = (h) => `2026-12-27T${h}:00:00Z`;
  const [v] = aggregate([
    { t: at("07"), assets: [] },
    { t: at("10"), assets: [github(4)] },
    { t: at("13"), assets: [github(5), ...web(1)] },
    { t: at("16"), assets: [github(5)] }, // doména neodpověděla
    { t: at("19"), assets: [github(5), ...web(3)] },
  ]).versions;
  assert.deepEqual([v.total, v.domain, v.windows, v.winUpdate], [14, 9, 8, 6]);
  assert.equal(aggregate([{ t: at("10"), assets: [github(4)] }]).versions[0].domain, null);
});
