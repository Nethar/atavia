// Zaheslovaný web: zeptá se na heslo, rozšifruje stránky a ukáže je. Soubory s daty jsou
// v data/N.js (nebo přímo ve stránce, je-li web v jednom souboru). Jejich obsah popisuje lock.rs.
(function () {
  "use strict";
  // { id, salt, iterations, single, texts } zapsané při vytvoření webu
  var L = window.LOCK, T = L.texts, C = LOCK_CRYPTO;
  // Klíč se pamatuje pro každou adresu zvlášť: na jednom hostingu může být víc webů z téhož
  // rodokmenu (se stejnou solí) a každý s jiným heslem.
  var SHARED = "web-" + L.salt;
  var STORE = SHARED + location.pathname.replace(/[^/]*$/, L.single ? "$&" : "");
  var subtle = window.crypto && window.crypto.subtle;
  var encoder = new TextEncoder(), decoder = new TextDecoder();
  var key = null, native = null, files = null, channel = null;

  function $(id) { return document.getElementById(id); }
  function failure(kind) { var e = new Error(kind); e.kind = kind; return e; }
  function fromBase64(s) {
    var b = atob(s), out = new Uint8Array(b.length);
    for (var i = 0; i < b.length; i++) out[i] = b.charCodeAt(i);
    return out;
  }
  function toBase64(bytes) { return btoa(String.fromCharCode.apply(null, bytes)); }

  // ── klíč ──
  // Úložiště může být v prohlížeči vypnuté, pak se heslo zadává na každé stránce znovu.
  // U webu otevřeného z disku je Chrome mezi stránkami občas vyprázdní, proto tam klíč drží i jméno
  // okna. Na internetu ne, jméno okna by si mohl přečíst web, na který vede odkaz.
  var disk = location.protocol === "file:";
  function stored() {
    var value = null;
    try { value = sessionStorage.getItem(STORE) || localStorage.getItem(STORE) || localStorage.getItem(SHARED); } catch (e) { /* vypnuté */ }
    if (!value && disk && window.name.indexOf(STORE + " ") === 0) value = window.name.slice(STORE.length + 1);
    return value;
  }
  function store(value, remember) {
    if (disk) window.name = STORE + " " + value;
    try {
      sessionStorage.setItem(STORE, value);
      if (remember) localStorage.setItem(STORE, value);
    } catch (e) { /* jen se nezapamatuje */ }
  }
  /** `all`: i klíč zapamatovaný ze starších webů, který nerozlišoval adresu. */
  function forget(all) {
    if (disk) window.name = "";
    try { sessionStorage.removeItem(STORE); localStorage.removeItem(STORE); if (all) localStorage.removeItem(SHARED); } catch (e) { /* nic uloženého */ }
  }
  /** Klíč z hesla. Mezery navíc a způsob zápisu diakritiky nerozhodují (stejně v lock.rs). */
  function derive(password) {
    var pass = encoder.encode(password.normalize("NFKC").trim().replace(/\s+/g, " "));
    var salt = fromBase64(L.salt);
    function slow() {
      return C.pbkdf2(pass, salt, L.iterations, function (part) { say(T.opening + " " + Math.round(part * 100) + " %"); });
    }
    if (!subtle) return slow();
    return subtle.importKey("raw", pass, "PBKDF2", false, ["deriveBits"]).then(function (k) {
      return subtle.deriveBits({ name: "PBKDF2", hash: "SHA-256", salt: salt, iterations: L.iterations }, k, 256);
    }).then(function (b) { return new Uint8Array(b); }, slow);
  }
  function useKey(raw) {
    key = raw;
    native = subtle ? subtle.importKey("raw", raw, "AES-GCM", false, ["decrypt"]) : null;
  }

  // ── zašifrované soubory ──
  // jeden soubor: balíky jsou v těle stránky, které se po odemčení vymění
  var blocks = document.querySelectorAll('script[type="text/plain"]');
  var packs = {}, order = [], waiting = {}, KEEP = 64e6;
  window.LOCK_DATA = function (n, text) { if (waiting[n]) waiting[n](text); };
  function read(n) {
    if (L.single) return blocks[n] ? Promise.resolve(blocks[n].textContent) : Promise.reject(failure("load"));
    return new Promise(function (resolve, reject) {
      var s = document.createElement("script");
      function end() { delete waiting[n]; s.remove(); reject(failure("load")); }
      waiting[n] = resolve;
      s.onload = s.onerror = end;
      s.src = "data/" + n + ".js?" + L.id;
      document.head.appendChild(s);
    });
  }
  function decrypt(n, data) {
    var nonce = data.subarray(0, 12), body = data.subarray(12), extra = encoder.encode(L.id + "/" + n);
    if (!native) {
      var out = C.gcmOpen(key, nonce, body, extra);
      return out || Promise.reject(failure("key"));
    }
    return native.then(function (k) {
      return subtle.decrypt({ name: "AES-GCM", iv: nonce, additionalData: extra }, k, body);
    }).then(function (b) { return new Uint8Array(b); }, function () { throw failure("key"); });
  }
  /** Rozšifrovaný balík číslo `n`; naposledy použité zůstávají v paměti. */
  function pack(n) {
    if (!packs[n]) {
      packs[n] = read(n).then(function (t) { return decrypt(n, fromBase64(t)); }).then(function (data) {
        order.push([n, data.length]);
        var size = order.reduce(function (s, x) { return s + x[1]; }, 0);
        while (size > KEEP && order.length > 1) { var old = order.shift(); size -= old[1]; delete packs[old[0]]; }
        return data;
      });
      packs[n].catch(function () { delete packs[n]; });
    }
    return packs[n];
  }
  /** Obsah souboru webu; velký soubor pokračuje v dalších balících. */
  function file(path) {
    var f = files[path];
    if (!f) return Promise.reject(failure("load"));
    var out = new Uint8Array(f[2]);
    function next(n, from, done) {
      if (done >= out.length) return f[3] ? C.inflate(out, f[3]) : out;
      return pack(n).then(function (data) {
        var part = data.subarray(from, from + out.length - done);
        if (!part.length) throw failure("load");
        out.set(part, done);
        return next(n + 1, 0, done + part.length);
      });
    }
    return Promise.resolve(next(f[0], f[1], 0));
  }
  function text(path) { return file(path).then(function (b) { return decoder.decode(b); }); }
  var TYPES = { jpg: "image/jpeg", png: "image/png", gif: "image/gif", webp: "image/webp", svg: "image/svg+xml", bmp: "image/bmp", avif: "image/avif", pdf: "application/pdf", txt: "text/plain;charset=utf-8" };
  var urls = {};
  /** Adresa rozšifrovaného média pro obrázek nebo odkaz. */
  function mediaUrl(path) {
    if (!urls[path]) {
      urls[path] = file(path).then(function (data) {
        var type = TYPES[path.split(".").pop().toLowerCase()] || "application/octet-stream";
        return URL.createObjectURL(new Blob([data], { type: type }));
      });
      urls[path].catch(function () { delete urls[path]; });
    }
    return urls[path];
  }

  // ── stránky ──
  // Každá stránka je tatáž adresa s dotazem: osoba-12.html#x je ?osoba-12#x. Hledaný text je
  // za křížkem, protože ten prohlížeč hostingu neposílá.
  function pageUrl(href) {
    var m = /^([\w-]+)\.html(?:\?q=([^#]*))?(#.*)?$/.exec(href);
    if (L.single || !m || !files[m[1] + ".html"]) return href;
    return "?" + m[1] + (m[2] != null ? "#q=" + m[2] : m[3] || "");
  }
  function currentPage() {
    if (L.single) return "index.html";
    var name = location.search.slice(1).split("&")[0] + ".html";
    return files[name] ? name : "index.html";
  }
  // pro skript webu (app.js)
  window.ATAVIA_LOCK = {
    url: pageUrl,
    query: function () { return location.hash.slice(0, 3) === "#q=" ? "?" + location.hash.slice(1) : ""; },
    image: function (path, set) { mediaUrl(path).then(set, function () {}); }
  };

  function run(code) {
    var s = document.createElement("script");
    s.textContent = code;
    document.body.appendChild(s);
  }
  function show() {
    var name = currentPage();
    // jeden soubor má styl a skript přímo ve stránce
    var parts = ["assets/style.css", "assets/data.js", "assets/app.js"].map(function (p) { return L.single ? "" : text(p); });
    return Promise.all([text(name)].concat(parts)).then(function (loaded) {
      var page = new DOMParser().parseFromString(loaded[0], "text/html");
      var scripts = [];
      page.querySelectorAll("script").forEach(function (s) {
        if (!s.src && s.textContent) scripts.push(s.textContent);
        s.remove();
      });
      page.querySelectorAll("noscript").forEach(function (n) { n.remove(); });
      page.querySelectorAll('img[src^="media/"]').forEach(function (img) {
        img.setAttribute("data-media", img.getAttribute("src"));
        img.removeAttribute("src");
      });
      page.querySelectorAll("a[href]").forEach(function (a) {
        var href = a.getAttribute("href");
        if (href.slice(0, 6) === "media/") {
          a.setAttribute("data-media", href);
          a.setAttribute("href", "#");
        } else a.setAttribute("href", pageUrl(href));
      });
      var footer = page.querySelector(".bottom");
      if (footer) {
        var lock = page.createElement("button");
        lock.textContent = T.lock;
        lock.title = T.lockTitle;
        lock.className = "lock-again";
        footer.appendChild(lock);
        lock.addEventListener("click", function () { forget(true); location.reload(); });
      }

      var root = document.documentElement;
      root.lang = page.documentElement.lang;
      root.setAttribute("data-theme", page.documentElement.getAttribute("data-theme") || "");
      document.title = page.title;
      var style = $("lock-style");
      style.textContent = loaded[1] || page.querySelector("style").textContent;
      style.textContent += "\n.lock-again { background: none; border: 1px solid var(--border); color: var(--muted); border-radius: 0.4rem; padding: 0.2rem 0.6rem; cursor: pointer; } @media print { .lock-again { display: none; } }";
      document.body.replaceWith(document.adoptNode(page.body));

      watchImages();
      document.addEventListener("click", openMedia);
      document.addEventListener("submit", openSearch);
      if (L.single) scripts.forEach(run);
      else scripts.concat(loaded[2], loaded[3]).forEach(run);
      restoreScroll();
    });
  }
  /** Obrázky se rozšifrují, až když se blíží na obrazovku. */
  function watchImages() {
    var images = document.querySelectorAll("img[data-media]");
    function load(img) {
      mediaUrl(img.getAttribute("data-media")).then(function (url) { img.src = url; }, function () {});
    }
    if (!window.IntersectionObserver) return images.forEach(load);
    var seen = new IntersectionObserver(function (list) {
      list.forEach(function (x) {
        if (!x.isIntersecting) return;
        seen.unobserve(x.target);
        load(x.target);
      });
    }, { rootMargin: "600px" });
    images.forEach(function (img) { seen.observe(img); });
  }
  function openMedia(e) {
    var a = e.target.closest && e.target.closest("a[data-media]");
    if (!a) return;
    e.preventDefault();
    var path = a.getAttribute("data-media");
    mediaUrl(path).then(function (url) {
      if (!a.hasAttribute("download")) { location.href = url; return; }
      var link = document.createElement("a");
      link.href = url;
      link.download = path.split("/").pop();
      link.click();
    }, function () { alert(T.failed); });
  }
  function openSearch(e) {
    var form = e.target, q = form.querySelector('input[name="q"]');
    if (!q || form.getAttribute("action") !== "hledani.html") return;
    e.preventDefault();
    var same = currentPage() === "hledani.html";
    location.href = pageUrl("hledani.html?q=" + encodeURIComponent(q.value));
    // na stránce hledání se změní jen část za křížkem, stránku je třeba načíst znovu
    if (same) location.reload();
  }
  /**
   * Obsah přibyl až po načtení, proto se posun stránky (Zpět, odkaz na místo) obnoví tady.
   */
  function restoreScroll() {
    var place = "y-" + STORE + location.search, target = null, y = null, how = performance.getEntriesByType("navigation")[0];
    try {
      target = location.hash && $(decodeURIComponent(location.hash.slice(1)));
      if (how && how.type !== "navigate") y = sessionStorage.getItem(place);
    } catch (e) { /* neplatná adresa nebo vypnuté úložiště */ }
    // v jednom souboru vybere stránku :target, který se na nový obsah nastaví až dalším přechodem
    if (target && L.single) { var hash = location.hash; location.replace("#"); location.replace(hash); }
    else if (y != null) scrollTo(0, +y);
    else if (target) target.scrollIntoView();
    addEventListener("pagehide", function () {
      try { if (stored()) sessionStorage.setItem(place, Math.round(scrollY)); } catch (e) { /* jen se neobnoví */ }
    });
  }

  // ── heslo ──
  function say(message, error) {
    var s = $("state");
    if (!s) return;
    s.textContent = message;
    s.className = error ? "error" : "";
  }
  function ask() {
    $("lock").hidden = false;
    $("password").focus();
  }
  /** Zkusí klíč; seznam souborů (balík 0) jde rozšifrovat jen správným heslem. */
  function open(raw) {
    useKey(raw);
    return pack(0).then(function (data) {
      files = JSON.parse(decoder.decode(C.inflate(data.subarray(4), new DataView(data.buffer, data.byteOffset).getUint32(0))));
    });
  }
  function report(e) {
    if (!$("lock")) return;
    $("lock").hidden = false;
    $("submit").disabled = false;
    say(e && e.kind === "key" ? T.wrong : T.failed, true);
  }

  $("show").addEventListener("change", function () { $("password").type = this.checked ? "text" : "password"; });
  $("form").addEventListener("submit", function (e) {
    e.preventDefault();
    if (!$("password").value.trim()) return;
    $("submit").disabled = true;
    say(T.opening);
    derive($("password").value).then(function (raw) {
      return open(raw).then(function () { store(toBase64(raw), $("remember").checked); return show(); });
    }).catch(function (e) {
      report(e);
      if ($("password")) $("password").select();
    });
  });

  // Karty téhož webu si klíč předají, aby se nová karta neptala znovu.
  try {
    channel = new BroadcastChannel(STORE);
    channel.onmessage = function (e) {
      if (e.data === "?") {
        if (files) channel.postMessage(toBase64(key));
      } else if (!files && typeof e.data === "string" && !$("submit").disabled) {
        open(fromBase64(e.data)).then(function () { store(e.data, false); return show(); }).catch(function () {});
      }
    };
  } catch (e) { /* bez spojení mezi kartami se jen zeptá */ }

  var known = stored();
  if (known) {
    open(fromBase64(known)).then(show).catch(function (e) {
      // heslo se od minule změnilo, nebo klíč patří jinému webu
      if (e && e.kind === "key") { forget(); ask(); } else report(e);
    });
  } else {
    ask();
    if (channel) channel.postMessage("?");
  }
})();
