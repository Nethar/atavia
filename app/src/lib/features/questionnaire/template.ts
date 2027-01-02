// Sestavení stránky dotazníku: jeden soubor HTML se vším uvnitř (styly, skript, údaje),
// který funguje v libovolném prohlížeči i bez internetu.
import script from "./page.js?raw";
import { tx } from "./texts";
import { escapeXml } from "$lib/util";

/** Údaje dotazníku z jádra (`questionnaire_data`). */
export interface Questionnaire {
  token: string;
  tree_name: string;
  root: number;
  persons: { id: number; name: string }[];
}

export interface Sender {
  name: string;
  email: string;
}

/** JSON bezpečný uvnitř <script> (nemůže ho ukončit ani otevřít komentář). */
function json(value: unknown): string {
  return JSON.stringify(value).replace(/</g, "\\u003c").replace(/>/g, "\\u003e").replace(/&/g, "\\u0026");
}

const fill = (s: string, vars: Record<string, string>) => s.replace(/\{(\w+)\}/g, (_, k) => vars[k] ?? "");

const STYLE = `
:root{--bg:#f6f3ee;--card:#fff;--ink:#2b2622;--muted:#6f655c;--line:#ddd3c7;--accent:#8a4b2a;--changed:#fff4d6;--ok:#2f7a3a;--warn:#a33}
*{box-sizing:border-box}
body{margin:0;background:var(--bg);color:var(--ink);font:16px/1.5 system-ui,-apple-system,"Segoe UI",Roboto,sans-serif}
header{background:var(--accent);color:#fff;padding:1.2rem 1rem}
header h1{margin:0;font-size:1.5rem;max-width:56rem;margin-inline:auto}
main,.intro,.send{max-width:56rem;margin:0 auto;padding:0 1rem}
.intro{padding-top:1rem}
.intro ol{padding-left:1.3rem}.intro li{margin:.3rem 0}
.draft{color:var(--muted);font-size:.92rem}
.person{background:var(--card);border:1px solid var(--line);border-radius:10px;padding:1rem;margin:1rem 0}
.person h2{margin:0 0 .2rem;font-size:1.25rem}.person h2 small{font-weight:normal;color:var(--muted);margin-left:.6rem;font-size:.9rem}
.person h3{margin:0 0 .5rem;font-size:1.05rem}
.person.new{border-style:dashed;background:#fdfbf8;margin:.8rem 0 0}
.rel{margin:0 0 .6rem;color:var(--muted);font-size:.92rem}
.grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(14rem,1fr));gap:.5rem .8rem}
label{display:flex;flex-direction:column;font-size:.85rem;color:var(--muted);gap:.15rem}
label.wide{margin-top:.6rem}
input,textarea,select{font:inherit;color:var(--ink);padding:.45rem .55rem;border:1px solid var(--line);border-radius:6px;background:#fff;width:100%}
input:focus,textarea:focus,select:focus{outline:2px solid var(--accent);outline-offset:-1px}
.changed{background:var(--changed);border-color:#d8b25a}
fieldset.union{border:1px solid var(--line);border-radius:8px;margin:.7rem 0 0;padding:.3rem .7rem .7rem}
legend{font-size:.85rem;color:var(--muted);padding:0 .3rem}
.buttons{display:flex;flex-wrap:wrap;gap:.4rem;margin-top:.7rem}
button{font:inherit;padding:.45rem .9rem;border-radius:6px;border:1px solid var(--accent);background:#fff;color:var(--accent);cursor:pointer}
button.primary{background:var(--accent);color:#fff}
button.remove{border-color:var(--line);color:var(--muted);margin-left:auto}
.send{background:var(--card);border:2px solid var(--accent);border-radius:10px;padding:1rem;margin:1.5rem auto}
.send h2{margin-top:0}
.send .buttons button{padding:.65rem 1.1rem}
.status{font-weight:600}.status.ok{color:var(--ok)}.status.warn{color:var(--warn)}
#count{color:var(--muted)}
#outbox textarea{font:13px/1.4 ui-monospace,Menlo,Consolas,monospace;min-height:10rem}
footer{color:var(--muted);text-align:center;font-size:.85rem;padding:1rem 1rem 2rem}
@media (max-width:30rem){.grid{grid-template-columns:1fr}button.remove{margin-left:0}}
`;

/** Celá stránka dotazníku. */
export function questionnaireHtml(q: Questionnaire, from: Sender): string {
  const t = tx();
  const p = t.page;
  const vars = { tree: q.tree_name, from: from.name.trim(), email: from.email.trim() };
  const title = q.tree_name ? fill(p.treeTitle, vars) : p.title;
  const to = vars.email ? fill(vars.from ? p.howToName : p.howTo, vars) : "";
  const how5 = fill(p.how5, { to }).replace(/ \./, ".");
  const pageTexts = { ...p, fieldLabels: t.fields };
  const mailButton = vars.email ? `<button type="button" id="mail">${escapeXml(p.mail)}</button>` : "";
  return `<!DOCTYPE html>
<html lang="${escapeXml(document.documentElement.lang || "cs")}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="generator" content="Atavia 2">
<title>${escapeXml(title)}</title>
<style>${STYLE}</style>
</head>
<body>
<header><h1>${escapeXml(title)}</h1></header>
<section class="intro">
<p>${escapeXml(p.hello)}<br>${escapeXml(vars.from ? fill(p.fromLine, vars) : p.fromLineAnon)}</p>
<h2>${escapeXml(p.howTitle)}</h2>
<ol>
<li>${escapeXml(p.how1)}</li>
<li>${escapeXml(p.how2)}</li>
<li>${escapeXml(p.how3)}</li>
<li>${escapeXml(p.how4)}</li>
<li>${escapeXml(how5)}</li>
</ol>
<p class="draft">${escapeXml(p.draft)}</p>
</section>
<main id="persons"></main>
<section class="send">
<h2>${escapeXml(p.sendTitle)}</h2>
<div class="grid">
<label>${escapeXml(p.yourName)}<input id="respondent" placeholder="${escapeXml(p.yourNameHint)}" autocomplete="name"></label>
</div>
<label class="wide">${escapeXml(p.generalNote)}<textarea id="note" rows="3"></textarea></label>
<p id="count"></p>
<div class="buttons">
<button type="button" class="primary" id="copy">${escapeXml(p.copy)}</button>
${mailButton}
<button type="button" id="file" title="${escapeXml(p.fileHint)}">${escapeXml(p.file)}</button>
</div>
<p id="status" class="status" role="status"></p>
<label id="outbox" class="wide" hidden>${escapeXml(p.textTitle)}<textarea id="out" readonly></textarea></label>
<p>${escapeXml(p.thanks)}</p>
</section>
<footer>${escapeXml(p.footer)}</footer>
<script type="application/json" id="q-data">${json(q)}</script>
<script type="application/json" id="q-texts">${json(pageTexts)}</script>
<script type="application/json" id="q-meta">${json({ email: vars.email })}</script>
<script>${script.replace(/<\/script/gi, "<\\/script")}</script>
</body>
</html>
`;
}

// Náhled v programu: stránka je jen ke čtení a běží v rámu bez přístupu k programu. Při psaní jména
// a e-mailu se vymění jen místa, kde se ukazují, takže náhled neproblikne a zůstane odrolovaný.
// Zmenšený je proto, aby pod návodem byly hned vidět i osoby.
const PREVIEW = `<style>html{zoom:.75}body{pointer-events:none}</style>
<script>
for (const el of document.body.children) el.inert = true;
addEventListener("keydown", (e) => { if (e.key === "Escape") parent.postMessage("questionnaire-escape", "*"); });
addEventListener("message", (e) => {
  if (e.source !== parent || typeof e.data !== "string") return;
  const next = new DOMParser().parseFromString(e.data, "text/html");
  for (const part of [".intro", ".send .buttons"]) {
    const el = next.querySelector(part);
    if (!el) continue;
    if (part === ".intro") el.inert = true;
    document.querySelector(part).replaceWith(el);
  }
});
</script>`;

/** Stránka dotazníku pro náhled v programu. Patří do rámu se `sandbox="allow-scripts"`. */
export function questionnairePreview(q: Questionnaire, from: Sender): string {
  const html = questionnaireHtml(q, from);
  const end = html.lastIndexOf("</body>");
  return html.slice(0, end) + PREVIEW + html.slice(end);
}
