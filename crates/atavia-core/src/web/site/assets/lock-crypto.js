// Rozšifrování zaheslovaného webu: PBKDF2-HMAC-SHA256, AES-256-GCM a rozbalení (deflate).
// Prohlížeč má šifrování vestavěné, ale pouští ho jen na adresách https. Na http a v některých
// telefonech při otevření souboru proto počítá tento skript. Ověřuje ho lock.test.mjs.
var LOCK_CRYPTO = (function () {
  "use strict";

  // ── SHA-256 ──
  var K = new Int32Array(64), H0 = new Int32Array(8);
  (function () {
    var n = 2, found = 0;
    function frac(x) { return ((x - Math.floor(x)) * 4294967296) | 0; }
    while (found < 64) {
      var prime = true;
      for (var d = 2; d * d <= n; d++) if (n % d === 0) { prime = false; break; }
      if (prime) {
        if (found < 8) H0[found] = frac(Math.sqrt(n));
        K[found++] = frac(Math.cbrt(n));
      }
      n++;
    }
  })();
  var W = new Int32Array(64);
  /** Jeden blok (16 slov ve W[0..16]) přičte ke stavu `from` a uloží do `to`. */
  function compress(from, to) {
    var i, x, y;
    for (i = 16; i < 64; i++) {
      x = W[i - 15]; y = W[i - 2];
      W[i] = (W[i - 16] + W[i - 7] +
        ((x >>> 7 | x << 25) ^ (x >>> 18 | x << 14) ^ (x >>> 3)) +
        ((y >>> 17 | y << 15) ^ (y >>> 19 | y << 13) ^ (y >>> 10))) | 0;
    }
    var a = from[0], b = from[1], c = from[2], d = from[3], e = from[4], f = from[5], g = from[6], h = from[7];
    for (i = 0; i < 64; i++) {
      var t = (h + ((e >>> 6 | e << 26) ^ (e >>> 11 | e << 21) ^ (e >>> 25 | e << 7)) + ((e & f) ^ (~e & g)) + K[i] + W[i]) | 0;
      var u = (((a >>> 2 | a << 30) ^ (a >>> 13 | a << 19) ^ (a >>> 22 | a << 10)) + ((a & b) ^ (a & c) ^ (b & c))) | 0;
      h = g; g = f; f = e; e = (d + t) | 0; d = c; c = b; b = a; a = (t + u) | 0;
    }
    to[0] = from[0] + a; to[1] = from[1] + b; to[2] = from[2] + c; to[3] = from[3] + d;
    to[4] = from[4] + e; to[5] = from[5] + f; to[6] = from[6] + g; to[7] = from[7] + h;
  }
  /** Zbytek zprávy `data` od stavu `state`, do kterého už vstoupilo `before` bajtů. */
  function finish(state, data, before) {
    var len = data.length, total = Math.ceil((len + 9) / 64) * 64;
    var buf = new Uint8Array(total);
    buf.set(data);
    buf[len] = 0x80;
    var view = new DataView(buf.buffer);
    view.setUint32(total - 8, Math.floor((before + len) / 536870912));
    view.setUint32(total - 4, ((before + len) << 3) >>> 0);
    var s = new Int32Array(state);
    for (var p = 0; p < total; p += 64) {
      for (var i = 0; i < 16; i++) W[i] = view.getInt32(p + i * 4);
      compress(s, s);
    }
    return s;
  }
  function bytes(words) {
    var out = new Uint8Array(words.length * 4), view = new DataView(out.buffer);
    for (var i = 0; i < words.length; i++) view.setInt32(i * 4, words[i]);
    return out;
  }

  /** PBKDF2-HMAC-SHA256, 32 bajtů. Počítá po částech, aby stránka nezamrzla; `progress(0..1)`. */
  function pbkdf2(password, salt, iterations, progress) {
    if (password.length > 64) password = bytes(finish(H0, password, 0));
    var pad = new Uint8Array(64), i;
    pad.set(password);
    var view = new DataView(pad.buffer);
    var inner = new Int32Array(8), outer = new Int32Array(8);
    for (i = 0; i < 16; i++) W[i] = view.getInt32(i * 4) ^ 0x36363636;
    compress(H0, inner);
    for (i = 0; i < 16; i++) W[i] = view.getInt32(i * 4) ^ 0x5c5c5c5c;
    compress(H0, outer);

    var first = new Uint8Array(salt.length + 4);
    first.set(salt);
    first[first.length - 1] = 1;
    var u = finish(outer, bytes(finish(inner, first, 64)), 64);
    var out = new Int32Array(u), done = 1;
    /** Blok z 32 bajtů otisku a doplnění (zpráva má 64 + 32 bajtů). */
    function block(words) {
      for (var j = 0; j < 8; j++) W[j] = words[j];
      W[8] = 0x80000000 | 0;
      for (j = 9; j < 15; j++) W[j] = 0;
      W[15] = 768;
    }
    return new Promise(function (resolve) {
      (function step() {
        var end = Math.min(iterations, done + 20000);
        for (; done < end; done++) {
          block(u); compress(inner, u);
          block(u); compress(outer, u);
          for (var j = 0; j < 8; j++) out[j] ^= u[j];
        }
        if (progress) progress(done / iterations);
        if (done >= iterations) resolve(bytes(out));
        else setTimeout(step, 0);
      })();
    });
  }

  // ── AES-256-GCM ──
  var SBOX = new Uint8Array(256), T0 = new Int32Array(256), T1 = new Int32Array(256), T2 = new Int32Array(256), T3 = new Int32Array(256);
  (function () {
    var p = 1, q = 1;
    do {
      p = (p ^ (p << 1) ^ (p & 0x80 ? 0x11b : 0)) & 255;
      q ^= q << 1; q ^= q << 2; q ^= q << 4; q &= 255;
      if (q & 0x80) q ^= 0x09;
      SBOX[p] = (q ^ (q << 1 | q >> 7) ^ (q << 2 | q >> 6) ^ (q << 3 | q >> 5) ^ (q << 4 | q >> 4) ^ 0x63) & 255;
    } while (p !== 1);
    SBOX[0] = 0x63;
    for (var i = 0; i < 256; i++) {
      var s = SBOX[i], d = (s << 1 ^ (s & 0x80 ? 0x11b : 0)) & 255;
      var t = d << 24 | s << 16 | s << 8 | (d ^ s);
      T0[i] = t; T1[i] = t >>> 8 | t << 24; T2[i] = t >>> 16 | t << 16; T3[i] = t >>> 24 | t << 8;
    }
  })();
  function expand(key) {
    var w = new Int32Array(60), view = new DataView(key.buffer, key.byteOffset, 32), rcon = 1;
    function sub(x) { return SBOX[x >>> 24] << 24 | SBOX[x >>> 16 & 255] << 16 | SBOX[x >>> 8 & 255] << 8 | SBOX[x & 255]; }
    for (var i = 0; i < 60; i++) {
      if (i < 8) { w[i] = view.getInt32(i * 4); continue; }
      var t = w[i - 1];
      if (i % 8 === 0) { t = sub(t << 8 | t >>> 24) ^ rcon << 24; rcon <<= 1; }
      else if (i % 8 === 4) t = sub(t);
      w[i] = w[i - 8] ^ t;
    }
    return w;
  }
  /** Zašifruje blok (a, b, c, d) do `o`. */
  function encrypt(w, a, b, c, d, o) {
    a ^= w[0]; b ^= w[1]; c ^= w[2]; d ^= w[3];
    for (var k = 4; k < 56; k += 4) {
      var e = T0[a >>> 24] ^ T1[b >>> 16 & 255] ^ T2[c >>> 8 & 255] ^ T3[d & 255] ^ w[k];
      var f = T0[b >>> 24] ^ T1[c >>> 16 & 255] ^ T2[d >>> 8 & 255] ^ T3[a & 255] ^ w[k + 1];
      var g = T0[c >>> 24] ^ T1[d >>> 16 & 255] ^ T2[a >>> 8 & 255] ^ T3[b & 255] ^ w[k + 2];
      d = T0[d >>> 24] ^ T1[a >>> 16 & 255] ^ T2[b >>> 8 & 255] ^ T3[c & 255] ^ w[k + 3];
      a = e; b = f; c = g;
    }
    o[0] = (SBOX[a >>> 24] << 24 | SBOX[b >>> 16 & 255] << 16 | SBOX[c >>> 8 & 255] << 8 | SBOX[d & 255]) ^ w[56];
    o[1] = (SBOX[b >>> 24] << 24 | SBOX[c >>> 16 & 255] << 16 | SBOX[d >>> 8 & 255] << 8 | SBOX[a & 255]) ^ w[57];
    o[2] = (SBOX[c >>> 24] << 24 | SBOX[d >>> 16 & 255] << 16 | SBOX[a >>> 8 & 255] << 8 | SBOX[b & 255]) ^ w[58];
    o[3] = (SBOX[d >>> 24] << 24 | SBOX[a >>> 16 & 255] << 16 | SBOX[b >>> 8 & 255] << 8 | SBOX[c & 255]) ^ w[59];
  }
  // násobení v GF(2^128) po bajtech (tabulka 256 násobků H a tabulka redukce)
  var RED = new Int32Array(256);
  for (var r = 0; r < 256; r++) {
    var hi = 0;
    for (var v = r, n = 0; n < 8; n++, v >>= 1) hi = hi >>> 1 ^ (v & 1 ? 0xe1000000 : 0);
    RED[r] = hi;
  }
  function ghash(h, parts, lengths) {
    var M = new Int32Array(1024), i, j, k;
    var a = h[0], b = h[1], c = h[2], d = h[3];
    for (i = 128; i; i >>= 1) {
      M[i * 4] = a; M[i * 4 + 1] = b; M[i * 4 + 2] = c; M[i * 4 + 3] = d;
      var low = d & 1;
      d = d >>> 1 | c << 31; c = c >>> 1 | b << 31; b = b >>> 1 | a << 31; a = a >>> 1 ^ (low ? 0xe1000000 : 0);
    }
    for (i = 2; i < 256; i *= 2) for (j = 1; j < i; j++) for (k = 0; k < 4; k++) M[(i + j) * 4 + k] = M[i * 4 + k] ^ M[j * 4 + k];
    var x0 = 0, x1 = 0, x2 = 0, x3 = 0;
    function mul() {
      var z0 = 0, z1 = 0, z2 = 0, z3 = 0;
      for (var n = 15; n >= 0; n--) {
        var word = n > 11 ? x3 : n > 7 ? x2 : n > 3 ? x1 : x0;
        var m = (word >>> (24 - (n & 3) * 8) & 255) * 4, out = z3 & 255;
        z3 = (z3 >>> 8 | z2 << 24) ^ M[m + 3];
        z2 = (z2 >>> 8 | z1 << 24) ^ M[m + 2];
        z1 = (z1 >>> 8 | z0 << 24) ^ M[m + 1];
        z0 = z0 >>> 8 ^ RED[out] ^ M[m];
      }
      x0 = z0; x1 = z1; x2 = z2; x3 = z3;
    }
    parts.forEach(function (data) {
      var len = data.length, view = new DataView(data.buffer, data.byteOffset, len), p = 0;
      for (; p + 16 <= len; p += 16) {
        x0 ^= view.getInt32(p); x1 ^= view.getInt32(p + 4); x2 ^= view.getInt32(p + 8); x3 ^= view.getInt32(p + 12);
        mul();
      }
      if (p < len) {
        var last = new Uint8Array(16);
        last.set(data.subarray(p));
        view = new DataView(last.buffer);
        x0 ^= view.getInt32(0); x1 ^= view.getInt32(4); x2 ^= view.getInt32(8); x3 ^= view.getInt32(12);
        mul();
      }
    });
    x0 ^= Math.floor(lengths[0] / 536870912); x1 ^= lengths[0] << 3;
    x2 ^= Math.floor(lengths[1] / 536870912); x3 ^= lengths[1] << 3;
    mul();
    return [x0, x1, x2, x3];
  }
  /** Rozšifruje AES-256-GCM (na konci dat je 16 bajtů ověření); `null`, nesedí-li klíč nebo data. */
  function gcmOpen(key, nonce, data, extra) {
    var w = expand(key), o = new Int32Array(4), len = data.length - 16;
    if (len < 0) return null;
    encrypt(w, 0, 0, 0, 0, o);
    var body = data.subarray(0, len);
    var tag = ghash(o, [extra, body], [extra.length, len]);
    var nv = new DataView(nonce.buffer, nonce.byteOffset, 12), n0 = nv.getInt32(0), n1 = nv.getInt32(4), n2 = nv.getInt32(8);
    encrypt(w, n0, n1, n2, 1, o);
    var tv = new DataView(data.buffer, data.byteOffset + len, 16), diff = 0, i;
    for (i = 0; i < 4; i++) diff |= tag[i] ^ o[i] ^ tv.getInt32(i * 4);
    if (diff) return null;
    var out = new Uint8Array(len), dv = new DataView(data.buffer, data.byteOffset, len), ov = new DataView(out.buffer), p = 0, ctr = 2;
    for (; p + 16 <= len; p += 16) {
      encrypt(w, n0, n1, n2, ctr++, o);
      ov.setInt32(p, dv.getInt32(p) ^ o[0]);
      ov.setInt32(p + 4, dv.getInt32(p + 4) ^ o[1]);
      ov.setInt32(p + 8, dv.getInt32(p + 8) ^ o[2]);
      ov.setInt32(p + 12, dv.getInt32(p + 12) ^ o[3]);
    }
    if (p < len) {
      encrypt(w, n0, n1, n2, ctr, o);
      for (i = 0; p < len; p++, i++) out[p] = data[p] ^ (o[i >> 2] >>> (24 - (i & 3) * 8) & 255);
    }
    return out;
  }

  // ── rozbalení (RFC 1951) ──
  var LEN = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
  var LEN_BITS = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
  var DIST = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
  var ORDER = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
  /** Tabulka pro 15 bitů: `symbol << 4 | délka kódu`. */
  function huffman(lengths) {
    var count = new Uint16Array(16), next = new Uint16Array(16), table = new Uint16Array(32768), i, code = 0, max = 1;
    for (i = 0; i < lengths.length; i++) count[lengths[i]]++;
    count[0] = 0;
    for (i = 1; i < 16; i++) { code = code + count[i - 1] << 1; next[i] = code; if (count[i]) max = i; }
    for (i = 0; i < lengths.length; i++) {
      var l = lengths[i];
      if (!l) continue;
      var c = next[l]++, rev = 0;
      for (var b = 0; b < l; b++) rev |= (c >> b & 1) << (l - 1 - b);
      for (; rev < 1 << max; rev += 1 << l) table[rev] = i << 4 | l;
    }
    return { table: table, mask: (1 << max) - 1 };
  }
  /** Rozbalí `data`, výsledek má `size` bajtů. */
  function inflate(data, size) {
    var out = new Uint8Array(size), op = 0, ip = 0, buf = 0, have = 0, last;
    function bits(n) {
      while (have < n) { buf |= data[ip++] << have; have += 8; }
      var v = buf & (1 << n) - 1;
      buf >>>= n; have -= n;
      return v;
    }
    function symbol(h) {
      while (have < 15) { buf |= (data[ip++] || 0) << have; have += 8; }
      var e = h.table[buf & h.mask], l = e & 15;
      if (!l) throw new Error("inflate");
      buf >>>= l; have -= l;
      return e >> 4;
    }
    do {
      last = bits(1);
      var type = bits(2), lit, dist, i;
      if (type === 0) {
        ip -= have >> 3; buf = 0; have = 0;
        var n = data[ip] | data[ip + 1] << 8;
        out.set(data.subarray(ip + 4, ip + 4 + n), op);
        ip += 4 + n; op += n;
        continue;
      }
      if (type === 1) {
        var fixed = new Uint8Array(288);
        for (i = 0; i < 288; i++) fixed[i] = i < 144 ? 8 : i < 256 ? 9 : i < 280 ? 7 : 8;
        lit = huffman(fixed);
        dist = huffman(new Uint8Array(30).fill(5));
      } else if (type === 2) {
        var nl = bits(5) + 257, nd = bits(5) + 1, nc = bits(4) + 4, cl = new Uint8Array(19), ls = new Uint8Array(nl + nd);
        for (i = 0; i < nc; i++) cl[ORDER[i]] = bits(3);
        var ch = huffman(cl);
        for (i = 0; i < nl + nd;) {
          var s = symbol(ch);
          if (s < 16) { ls[i++] = s; continue; }
          var value = s === 16 ? ls[i - 1] : 0, times = s === 16 ? 3 + bits(2) : s === 17 ? 3 + bits(3) : 11 + bits(7);
          while (times--) ls[i++] = value;
        }
        lit = huffman(ls.subarray(0, nl));
        dist = huffman(ls.subarray(nl));
      } else throw new Error("inflate");
      for (;;) {
        var x = symbol(lit);
        if (x < 256) { out[op++] = x; continue; }
        if (x === 256) break;
        var length = LEN[x - 257] + bits(LEN_BITS[x - 257]);
        var ds = symbol(dist), back = DIST[ds] + bits(ds < 4 ? 0 : (ds >> 1) - 1);
        for (; length--; op++) out[op] = out[op - back];
      }
    } while (!last);
    return out;
  }

  return { pbkdf2: pbkdf2, gcmOpen: gcmOpen, inflate: inflate };
})();
