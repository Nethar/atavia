// Jazyk webu. Úvodní stránka se podle prohlížeče otevře v jazyce návštěvníka; přepnutí nahoře se pamatuje
// a má přednost. Ostatní stránky (odkazy z e-mailů, vyhledávačů a programu) se samy nemění, jen to nabídnou.
(function () {
  var KEY = "atavia-jazyk";
  var here = document.documentElement.lang;
  var home = document.currentScript.hasAttribute("data-home");
  var offers = {
    cs: ["Tato stránka je i česky.", "Přepnout do češtiny", "Zavřít"],
    sk: ["Táto stránka je aj po slovensky.", "Prepnúť do slovenčiny", "Zavrieť"],
    pl: ["Ta strona jest też po polsku.", "Przełącz na polski", "Zamknij"],
    de: ["Diese Seite gibt es auch auf Deutsch.", "Zu Deutsch wechseln", "Schließen"],
    en: ["This page is also available in English.", "Switch to English", "Close"],
  };

  // stejná stránka v ostatních jazycích: jazyk → cesta
  var pages = {};
  document.querySelectorAll('link[rel="alternate"][hreflang]').forEach(function (l) {
    if (l.hreflang !== "x-default") pages[l.hreflang] = new URL(l.href).pathname;
  });

  function remember(lang) {
    try { localStorage.setItem(KEY, lang); } catch (e) { /* bez úložiště se volba jen nezapamatuje */ }
  }
  function remembered() {
    try { return localStorage.getItem(KEY); } catch (e) { return null; }
  }
  /** První z jazyků prohlížeče, ve kterém web je. Komu web v žádném z nich není (třeba francouzsky), dostane angličtinu. */
  function preferred() {
    var list = navigator.languages && navigator.languages.length ? navigator.languages : [navigator.language || ""];
    for (var i = 0; i < list.length; i++) {
      var l = list[i].toLowerCase().split("-")[0];
      if (pages[l]) return l;
    }
    return list[0] && pages.en ? "en" : null;
  }

  var own = remembered();
  var wanted = pages[own] ? own : preferred();
  // přesměrovává se jen z české úvodní stránky, takže odkaz přímo na jiný jazyk vždy platí a nic se nezacyklí
  // vyhledávače se hlásí anglicky, česká úvodní stránka by jim jinak zmizela
  var robot = /bot|crawl|spider|slurp/i.test(navigator.userAgent || "");
  if (home && here === "cs" && wanted && wanted !== "cs" && !robot) {
    location.replace(pages[wanted] + location.search + location.hash);
    return;
  }

  document.addEventListener("DOMContentLoaded", function () {
    document.querySelectorAll("a.lang").forEach(function (a) {
      a.addEventListener("click", function () {
        remember(a.dataset.lang);
        a.href = a.href.split("#")[0] + location.hash;
      });
    });

    // otevřený přepínač zavře klik vedle a Esc
    var menu = document.querySelector("details.langs");
    if (menu) {
      document.addEventListener("click", function (e) { if (!menu.contains(e.target)) menu.open = false; });
      document.addEventListener("keydown", function (e) { if (e.key === "Escape") menu.open = false; });
    }

    if (!wanted || wanted === here || !offers[wanted]) return;
    var bar = document.createElement("div");
    bar.className = "lang-offer";
    bar.lang = wanted;
    var go = document.createElement("a");
    go.href = pages[wanted] + location.hash;
    go.textContent = offers[wanted][1];
    go.addEventListener("click", function () { remember(wanted); });
    var close = document.createElement("button");
    close.type = "button";
    close.textContent = "×";
    close.setAttribute("aria-label", offers[wanted][2]);
    close.addEventListener("click", function () { remember(here); bar.remove(); });
    bar.append(offers[wanted][0] + " ", go, close);
    document.body.prepend(bar);
  });
})();
