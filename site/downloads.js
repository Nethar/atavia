// Dřívější odkazy na části úvodní stránky (používají je i starší verze programu)
// vedou na podstránky, kam se ty části přestěhovaly.
{
  const moved = { "#stazeni": "stazeni.html", "#testovani": "stazeni.html#testovani", "#ancestry1": "ancestry1.html" };
  if (/(^|\/)(index\.html)?$/.test(location.pathname) && moved[location.hash]) location.replace(moved[location.hash]);
}

// Systém návštěvníka: "Windows", "macOS", "Linux", "phone" (telefon nebo tablet), nebo null.
const visitorOs = (() => {
  const ua = navigator.userAgent;
  // iPad se hlásí jako Mac, pozná se podle dotykové obrazovky
  if (/Android|iPhone|iPad|iPod/i.test(ua) || (/Mac/i.test(ua) && navigator.maxTouchPoints > 1)) return "phone";
  return /Windows/i.test(ua) ? "Windows" : /Mac/i.test(ua) ? "macOS" : /Linux/i.test(ua) ? "Linux" : null;
})();
if (visitorOs) document.body.dataset.os = visitorOs;

// Tlačítko na úvodní stránce nabídne systém návštěvníka.
{
  const button = document.querySelector("[data-os-button]");
  if (visitorOs && visitorOs !== "phone" && button) button.lastChild.textContent = ` Stáhnout pro ${visitorOs}`;
}

// Stránka Stažení: rozbalení dalších souborů a panel pro telefon.
{
  const more = document.getElementById("dalsi-soubory");
  const openForHash = () => {
    const target = location.hash.length > 1 && document.getElementById(location.hash.slice(1));
    if (!more || !target || !more.contains(target)) return;
    more.open = true;
    target.scrollIntoView();
  };
  if (more && !visitorOs) more.open = true;
  openForHash();
  addEventListener("hashchange", openForHash);

  // Windows 7 se hlásí jako NT 6.1, Windows 8 a 8.1 jako 6.2 a 6.3, Windows 10 a 11 jako 10.0.
  const oldWindows = document.getElementById("stare-windows");
  if (oldWindows && /Windows NT [1-6]\./i.test(navigator.userAgent)) {
    oldWindows.hidden = false;
    more.open = true;
  }

  const phone = document.getElementById("telefon");
  if (phone && visitorOs === "phone") {
    const url = "https://atavia.nethar.cz/stazeni.html";
    phone.hidden = false;
    more.querySelector("summary").textContent = "Přesto chci stáhnout soubor sem";
    if (navigator.share) {
      document.getElementById("poslat").addEventListener("click", (e) => {
        e.preventDefault();
        navigator.share({ title: "Atavia 2", url }).catch(() => {}); // zavřená nabídka sdílení není chyba
      });
    }
    const copy = document.getElementById("kopirovat");
    copy.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(url);
        copy.textContent = "Zkopírováno";
      } catch {
        copy.textContent = "Nešlo zkopírovat, opište adresu níže";
      }
    });
  }
}

// Odkazy ke stažení poslední vydané verze: seznam zapisuje vydání (update/soubory.json),
// bez něj se vezmou soubory z GitHub Releases (vydání nightly).
(async function () {
  const box = document.getElementById("downloads");
  const info = document.getElementById("release-info");
  if (!box) return;
  const releasesPage = "https://github.com/nethar/atavia/releases";

  const KINDS = [
    { os: "Windows", test: /_x64-setup\.exe$/i, label: "Instalátor pro Windows 10 a 11 (64bit)" },
    // jen v seznamu, nikdy jako hlavní tlačítko (prohlížeč 32bitová Windows nepozná, viz `secondary`)
    { os: "Windows", test: /_x86-setup\.exe$/i, label: "Starší počítače s 32bitovými Windows 10", secondary: true },
    { os: "Windows", test: /_x64-portable\.zip$/i, label: "Přenosná verze na flashku (ZIP)", secondary: true },
    { os: "macOS", test: /aarch64\.dmg$/i, label: "Mac s procesorem Apple (M1 a novější)" },
    { os: "macOS", test: /x64\.dmg$/i, label: "Mac s procesorem Intel" },
    { os: "Linux", test: /\.AppImage$/i, label: "AppImage (většina distribucí)" },
    { os: "Linux", test: /\.deb$/i, label: "Balíček .deb (Debian, Ubuntu, Mint)" },
    { os: "Linux", test: /\.rpm$/i, label: "Balíček .rpm (Fedora, openSUSE)" },
  ];

  function fallback(text) {
    box.innerHTML = "";
    const p = document.createElement("p");
    p.innerHTML = `${text} Všechny verze najdete na <a href="${releasesPage}">stránce vydání na GitHubu</a>.`;
    box.append(p);
    const more = document.getElementById("dalsi-soubory");
    if (more) more.open = true;
  }

  // Seznam z vlastní domény ve stejném tvaru, jaký vrací GitHub; null = není nebo nejde načíst.
  async function ownFiles() {
    try {
      const res = await fetch("/update/soubory.json");
      if (!res.ok) return null;
      const { date, files } = await res.json();
      if (!files.length) return null;
      const assets = files.map((f) => ({ name: f.name, size: f.size, browser_download_url: f.url, updated_at: date }));
      return [{ tag_name: "nightly", assets }];
    } catch {
      return null;
    }
  }

  let releases = await ownFiles();
  if (!releases) try {
    const res = await fetch("https://api.github.com/repos/nethar/atavia/releases?per_page=20");
    if (!res.ok) throw new Error(res.status);
    releases = await res.json();
    // kopie instalaček jen pro aktualizace (kvůli statistikám), na webu se nenabízejí
    for (const r of releases) r.assets = r.assets.filter((a) => !a.name.startsWith("update_"));
  } catch {
    fallback("Odkazy se nepodařilo načíst.");
    return;
  }
  const usable = releases.filter((r) => !r.draft && r.assets.some((a) => KINDS.some((k) => k.test.test(a.name))));
  const release = usable.find((r) => r.tag_name !== "nightly") ?? usable.find((r) => r.tag_name === "nightly");
  if (!release) {
    fallback("Zatím není k dispozici žádná verze ke stažení.");
    return;
  }

  box.innerHTML = "";

  // Hlavní tlačítko pro systém návštěvníka; ostatní soubory zůstávají v seznamu pod ním.
  const myOs = visitorOs;
  const main = myOs && KINDS.filter((k) => k.os === myOs && !k.secondary).map((k) => ({ kind: k, asset: release.assets.find((a) => k.test.test(a.name)) })).find((x) => x.asset);
  if (main) {
    const p = document.createElement("p");
    p.className = "main-download";
    const a = document.createElement("a");
    a.className = "button";
    a.href = main.asset.browser_download_url;
    a.textContent = `Stáhnout pro ${myOs}`;
    a.title = main.asset.name;
    const small = document.createElement("span");
    small.className = "note";
    small.textContent = ` ${main.kind.label}, ${Math.round(main.asset.size / 1e6)} MB`;
    p.append(a, small);
    const box = document.getElementById("download-main");
    box.append(p);
    // Prohlížeč neprozradí, jaký má Mac procesor, proto je druhá možnost hned u tlačítka.
    const intel = myOs === "macOS" && release.assets.find((x) => /x64\.dmg$/i.test(x.name));
    if (intel) {
      const other = document.createElement("p");
      const link = document.createElement("a");
      link.href = intel.browser_download_url;
      link.textContent = "Stáhněte verzi pro Intel";
      other.append("Máte starší Mac s procesorem Intel (poznáte to v nabídce Apple → O tomto Macu)? ", link, ".");
      box.append(other);
    }
  }

  const order = ["Windows", "macOS", "Linux"].sort((a, b) => (b === myOs) - (a === myOs));
  for (const os of order) {
    const items = KINDS.filter((k) => k.os === os)
      .map((k) => ({ kind: k, asset: release.assets.find((a) => k.test.test(a.name)) }))
      .filter((x) => x.asset);
    if (!items.length) continue;
    const div = document.createElement("div");
    div.className = "download";
    div.innerHTML = `<h3>${os}</h3><ul></ul>`;
    const ul = div.querySelector("ul");
    for (const { kind, asset } of items) {
      const li = document.createElement("li");
      const a = document.createElement("a");
      a.href = asset.browser_download_url;
      a.textContent = kind.label;
      li.append(a, ` (${Math.round(asset.size / 1e6)} MB)`);
      ul.append(li);
    }
    box.append(div);
  }
  // Číslo verze je v názvu souborů, např. „Atavia.2_2.0.91_x64-setup.exe“.
  const named = release.assets.map((a) => a.name.match(/_(\d+\.\d+\.\d+[^_]*)_/)).find(Boolean);
  const version = named ? named[1] : release.tag_name.replace(/^v/, "");
  // Čas sestavení = kdy se nahrály soubory této verze (vydání „nightly“ se používá opakovaně).
  const times = release.assets
    .filter((a) => !named || a.name.includes(`_${version}_`))
    .map((a) => Date.parse(a.updated_at || a.created_at))
    .filter((t) => !Number.isNaN(t));
  const built = new Date(times.length ? Math.max(...times) : Date.parse(release.published_at || release.created_at));
  const when = built.toLocaleString("cs-CZ", {
    timeZone: "Europe/Prague",
    day: "numeric",
    month: "numeric",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
  info.textContent =
    release.tag_name === "nightly" ? `Verze ${version}, vydaná ${when}.` : `Verze ${version}, vydaná ${when}.`;
  const nightly = usable.find((r) => r.tag_name === "nightly");
  if (nightly && nightly !== release) {
    const a = document.createElement("a");
    a.href = nightly.html_url;
    a.textContent = "nejnovější vývojová verze";
    info.append(" Pro odvážné je k dispozici i ", a, ".");
  }
})();

// E-mail skládaný až v prohlížeči, aby ho nesbíraly roboti z HTML.
for (const el of document.querySelectorAll(".mail")) {
  const rev = (s) => s.split("").reverse().join("");
  const addr = rev(el.dataset.u) + "\u0040" + rev(el.dataset.d);
  const a = document.createElement("a");
  a.href = "mai" + "lto:" + addr + "?subject=" + encodeURIComponent("Atavia 2");
  a.textContent = addr;
  el.replaceChildren(a);
}
