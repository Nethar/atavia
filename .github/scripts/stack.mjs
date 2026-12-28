// Převede stopu v popisu chyby od uživatele („PersonCardView (chunks/Ab.js:12:345)“) na soubory
// a řádky zdrojového kódu.
//
//   node .github/scripts/stack.mjs popis.txt          (nebo popis na standardní vstup)
//   node .github/scripts/stack.mjs --here popis.txt   (chyba ze sestavení současného kódu)
//
// Mapy zdrojů se nikam neukládají: stejný kód dá pokaždé stejné soubory, takže se rozhraní
// nahlášené verze sestaví znovu z gitu, tentokrát s mapami (asi minuta).
import { execFileSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { SourceMap } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = fileURLToPath(new URL("../../", import.meta.url));
const FRAME = /\((\S+\.js):(\d+):(\d+)\)/;

export function reportedVersion(text) {
  return /^Atavia (\d+\.\d+\.\d+)/m.exec(text)?.[1] ?? null;
}

/** Popis s doplněnými místy ve zdroji; `load` vrátí mapu souboru, nebo null. */
export function resolveStack(text, load) {
  const maps = new Map();
  return text
    .split("\n")
    .map((line) => {
      const m = FRAME.exec(line);
      if (!m) return line;
      const [, file, row, column] = m;
      if (!maps.has(file)) {
        const payload = load(file);
        maps.set(file, payload && new SourceMap(payload));
      }
      const map = maps.get(file);
      if (!map) return `${line}  → soubor v sestavení není`;
      const e = map.findEntry(Number(row) - 1, Number(column) - 1);
      if (!e?.originalSource) return `${line}  → ?`;
      return `${line}  → ${e.originalSource.replace(/^(\.\.\/)+/, "")}:${e.originalLine + 1}:${e.originalColumn + 1}`;
    })
    .join("\n");
}

function main() {
  const args = process.argv.slice(2);
  const here = args.includes("--here");
  const file = args.find((a) => !a.startsWith("--"));
  const text = readFileSync(file ?? 0, "utf8");
  const run = (cmd, params, cwd, env) =>
    execFileSync(cmd, params, { cwd, stdio: ["ignore", "ignore", "inherit"], env: { ...process.env, ...env }, shell: process.platform === "win32" });

  const dir = mkdtempSync(join(tmpdir(), "atavia-stopa-"));
  const tree = join(dir, "kod");
  let commit = "HEAD";
  if (!here) {
    const version = reportedVersion(text);
    if (!version) throw new Error("V popisu není verze programu („Atavia 2.x.y“).");
    commit = execFileSync("git", ["log", "--all", "--format=%H", "-1", `--grep=^Verze ${version.replaceAll(".", "\\.")}$`], { cwd: root, encoding: "utf8" }).trim();
    if (!commit) throw new Error(`Commit „Verze ${version}“ v gitu není (zkuste git fetch).`);
  }
  try {
    let app = join(root, "app");
    if (!here) {
      run("git", ["worktree", "add", "--detach", tree, commit], root);
      app = join(tree, "app");
      run("npm", ["ci"], app);
    }
    run("npm", ["run", "build"], app, { ATAVIA_SOURCEMAP: "1" });
    const load = (name) => {
      const map = join(app, "build/_app/immutable", `${name}.map`);
      return existsSync(map) ? JSON.parse(readFileSync(map, "utf8")) : null;
    };
    console.log(resolveStack(text, load));
  } finally {
    if (!here) run("git", ["worktree", "remove", "--force", tree], root);
    rmSync(dir, { recursive: true, force: true });
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main();
