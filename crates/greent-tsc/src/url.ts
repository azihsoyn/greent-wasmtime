// `URL` and `URLSearchParams`, as in the URL Standard, for programs that name
// them. Names of hosts outside ASCII are not supported: they need tables.

function __urlFail(input: string): never {
  const e = new __UrlError("Invalid URL");
  e.input = input;
  throw e;
}
class __UrlError extends TypeError {
  code: string = "ERR_INVALID_URL";
  input: string = "";
}

// What is percent-encoded in each part, over the controls and what is not
// ASCII: a bit for each in `__URL_BITS`, by character. The last two are what a
// host must not have, of a special scheme or another.
const __IN_ANY = 1, __IN_FRAGMENT = 2, __IN_QUERY = 4, __IN_SPECIAL_QUERY = 8, __IN_PATH = 16, __IN_USER = 32, __IN_FORM = 64, __IN_DOMAIN = 128, __IN_HOST = 256;
const __URL_BITS: number[] = __urlBits();
function __urlBits(): number[] {
  const sets = ["", " \"<>`", " \"#<>", " \"#<>'", " \"#<>?^`{}", " \"#<>?^`{}/:;=@[\\]|", " !\"#$%&'()+,/:;<=>?@[\\]^`{|}~", " #/:<>?@[\\]^|%"], out: number[] = [];
  for (let c = 0; c < 128; c++) {
    let bits = c < 32 || c === 127 ? 255 : 0;
    for (let i = 0; i < sets.length; i++) if (sets[i].includes(String.fromCharCode(c))) bits |= 1 << i;
    if (c === 0 || c === 9 || c === 10 || c === 13 || " #/:<>?@[\\]^|".includes(String.fromCharCode(c))) bits |= __IN_HOST;
    out.push(bits);
  }
  return out;
}
function __withoutTabs(s: string): string {
  return s.includes("\t") || s.includes("\n") || s.includes("\r") ? s.replaceAll("\t", "").replaceAll("\n", "").replaceAll("\r", "") : s;
}

// The bytes of `s` in UTF-8, each with a sign. Half a surrogate pair is U+FFFD.
function __percentEncode(s: string, set: number): string {
  const bits = __URL_BITS;
  let out = "", from = 0;
  for (let i = 0; i < s.length; i++) {
    let c = s.charCodeAt(i);
    if (c < 128 && (bits[c] & set) === 0) continue;
    out += s.slice(from, i);
    if (c < 128) out += __percent(c);
    else if (c < 0x800) out += __percent(0xc0 | (c >> 6)) + __percent(0x80 | (c & 63));
    else {
      if (c >= 0xd800 && c <= 0xdfff) {
        const low = i + 1 < s.length ? s.charCodeAt(i + 1) : 0;
        if (c < 0xdc00 && low >= 0xdc00 && low <= 0xdfff) {
          c = 0x10000 + ((c & 0x3ff) << 10) + (low & 0x3ff);
          i++;
        } else c = 0xfffd;
      }
      if (c > 0xffff) out += __percent(0xf0 | (c >> 18)) + __percent(0x80 | ((c >> 12) & 63));
      else out += __percent(0xe0 | (c >> 12));
      out += __percent(0x80 | ((c >> 6) & 63)) + __percent(0x80 | (c & 63));
    }
    from = i + 1;
  }
  return from === 0 ? s : out + s.slice(from);
}
function __hexOf(c: number): number {
  return c >= 48 && c <= 57 ? c - 48 : c >= 65 && c <= 70 ? c - 55 : c >= 97 && c <= 102 ? c - 87 : -1;
}
// Bytes that are no UTF-8 are U+FFFD. A sign without two digits stays.
function __percentDecode(s: string): string {
  let i = s.indexOf("%");
  if (i < 0) return s;
  let out = s.slice(0, i);
  const n = s.length;
  const byte = (at: number): number => {
    if (at + 2 >= n || s.charCodeAt(at) !== 37) return -1;
    const high = __hexOf(s.charCodeAt(at + 1)), low = __hexOf(s.charCodeAt(at + 2));
    return high < 0 || low < 0 ? -1 : high * 16 + low;
  };
  while (i < n) {
    const b = byte(i);
    if (b < 0) {
      const next = s.indexOf("%", i + 1), end = next < 0 ? n : next;
      out += s.slice(i, end);
      i = end;
      continue;
    }
    i += 3;
    if (b < 128) { out += String.fromCharCode(b); continue; }
    const more = b >= 0xc2 && b < 0xe0 ? 1 : b >= 0xe0 && b < 0xf0 ? 2 : b >= 0xf0 && b < 0xf5 ? 3 : 0;
    let code = b & (63 >> more), done = 0;
    while (done < more) {
      const next = byte(i);
      const least = done > 0 ? 0x80 : b === 0xe0 ? 0xa0 : b === 0xf0 ? 0x90 : 0x80, most = done > 0 ? 0xbf : b === 0xed ? 0x9f : b === 0xf4 ? 0x8f : 0xbf;
      if (next < least || next > most) break;
      code = code * 64 + (next & 63);
      i += 3;
      done++;
    }
    out += more === 0 || done < more ? "\ufffd" : String.fromCodePoint(code);
  }
  return out;
}

// `s` with U+FFFD for each half of a surrogate pair.
function __wellFormed(s: string): string {
  let out = "", from = 0;
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    if (c < 0xd800 || c > 0xdfff) continue;
    const low = i + 1 < s.length ? s.charCodeAt(i + 1) : 0;
    if (c < 0xdc00 && low >= 0xdc00 && low <= 0xdfff) { i++; continue; }
    out += s.slice(from, i) + "\ufffd";
    from = i + 1;
  }
  return from === 0 ? s : out + s.slice(from);
}

function __isAlpha(c: number): boolean { return (c | 32) >= 97 && (c | 32) <= 122; }
function __isDigit(c: number): boolean { return c >= 48 && c <= 57; }
function __codeAt(s: string, i: number): number { return i < s.length ? s.charCodeAt(i) : -1; }
// The port that a special scheme has by itself, or -1 for `file`; -2 for
// others.
function __portOf(scheme: string): number {
  return scheme === "http" || scheme === "ws" ? 80 : scheme === "https" || scheme === "wss" ? 443 : scheme === "ftp" ? 21 : scheme === "file" ? -1 : -2;
}
function __isDrive(s: string, exact: boolean): boolean {
  if (s.length < 2 || !__isAlpha(s.charCodeAt(0)) || (s.charAt(1) !== ":" && s.charAt(1) !== "|")) return false;
  return exact ? s.length === 2 : s.length === 2 || "/\\?#".includes(s.charAt(2));
}

// A part of an IPv4 address, or -1.
function __hostNumber(s: string): number {
  if (s === "") return -1;
  let base = 10, at = 0, v = 0;
  if (s.length > 1 && s.charAt(0) === "0") {
    base = s.charAt(1) === "x" || s.charAt(1) === "X" ? 16 : 8;
    at = base === 16 ? 2 : 1;
  }
  for (; at < s.length; at++) {
    const d = __hexOf(s.charCodeAt(at));
    if (d < 0 || d >= base) return -1;
    v = v * base + d;
  }
  return v;
}
function __isNumeric(s: string): boolean {
  if (s === "") return false;
  for (let i = 0; i < s.length; i++) if (!__isDigit(s.charCodeAt(i))) return __hostNumber(s) >= 0;
  return true;
}
function __hostV6(s: string): string | null {
  const parts: number[] = [];
  let gap = -1, i = 0;
  const n = s.length;
  if (__codeAt(s, 0) === 58) {
    if (__codeAt(s, 1) !== 58) return null;
    i = 2;
    gap = 0;
  }
  while (i < n) {
    if (parts.length === 8) return null;
    if (s.charAt(i) === ":") {
      if (gap >= 0) return null;
      i++;
      gap = parts.length;
      continue;
    }
    let v = 0, digits = 0;
    while (digits < 4 && i < n && __hexOf(s.charCodeAt(i)) >= 0) { v = v * 16 + __hexOf(s.charCodeAt(i++)); digits++; }
    if (__codeAt(s, i) === 46) {
      if (digits === 0 || parts.length > 6) return null;
      const last = s.slice(i - digits).split(".");
      if (last.length !== 4) return null;
      const bytes: number[] = [];
      for (const p of last) {
        if (p === "" || p.length > 3 || (p.length > 1 && p.charAt(0) === "0")) return null;
        let b = 0;
        for (let k = 0; k < p.length; k++) {
          if (!__isDigit(p.charCodeAt(k))) return null;
          b = b * 10 + p.charCodeAt(k) - 48;
        }
        if (b > 255) return null;
        bytes.push(b);
      }
      parts.push(bytes[0] * 256 + bytes[1]);
      parts.push(bytes[2] * 256 + bytes[3]);
      i = n;
      break;
    }
    if (i < n) {
      if (s.charAt(i) !== ":" || digits === 0) return null;
      i++;
      if (i === n) return null;
    }
    parts.push(v);
  }
  if (gap >= 0) {
    if (parts.length === 8) return null;
    const after = parts.splice(gap, parts.length - gap);
    while (parts.length + after.length < 8) parts.push(0);
    for (const v of after) parts.push(v);
  } else if (parts.length !== 8) return null;
  // The first of the longest runs of zeros is left out.
  let from = -1, longest = 1;
  for (let k = 0; k < 8; k++) {
    let run = 0;
    while (k + run < 8 && parts[k + run] === 0) run++;
    if (run > longest) { from = k; longest = run; }
    k += run;
  }
  let out = "[";
  for (let k = 0; k < 8; k++) {
    if (k === from) {
      out += k === 0 ? "::" : ":";
      k += longest - 1;
      continue;
    }
    out += parts[k].toString(16);
    if (k < 7) out += ":";
  }
  return out + "]";
}
function __onlyAscii(s: string): boolean {
  for (let i = 0; i < s.length; i++) if (s.charCodeAt(i) > 127) return false;
  return true;
}
// Punycode (RFC 3492) of a part of a name.
function __punycode(s: string): string {
  const points: number[] = [];
  let out = "";
  for (const c of s) { const p = c.codePointAt(0)!; points.push(p); if (p < 128) out += c; }
  const basic = out.length;
  if (basic === points.length) return s;
  let done = basic, n = 128, delta = 0, bias = 72;
  if (basic > 0) out += "-";
  while (done < points.length) {
    let next = 0x7fffffff;
    for (let i = 0; i < points.length; i++) if (points[i] >= n && points[i] < next) next = points[i];
    delta += (next - n) * (done + 1);
    n = next;
    for (let i = 0; i < points.length; i++) {
      if (points[i] < n) delta++;
      if (points[i] !== n) continue;
      let q = delta;
      for (let k = 36; ; k += 36) {
        const t = k <= bias ? 1 : k >= bias + 26 ? 26 : k - bias;
        if (q < t) break;
        const digit = t + (q - t) % (36 - t);
        out += String.fromCharCode(digit < 26 ? 97 + digit : 22 + digit);
        q = Math.floor((q - t) / (36 - t));
      }
      out += String.fromCharCode(q < 26 ? 97 + q : 22 + q);
      delta = Math.floor(delta / (done === basic ? 700 : 2));
      delta += Math.floor(delta / (done + 1));
      let k = 0;
      for (; delta > 455; k += 36) delta = Math.floor(delta / 35);
      bias = k + Math.floor(36 * delta / (delta + 38));
      delta = 0;
      done++;
    }
    delta++;
    n++;
  }
  return "xn--" + out;
}
// The ranges whose characters Unicode's normal forms can change, and others
// that are no letters. `normalize` itself would bring its tables along.
const __HOST_REFUSED: number[] = [
  0x80, 0xac, 0xae, 0xb6, 0xb8, 0xbf, 0xd7, 0xd7, 0xf7, 0xf7, 0x132, 0x133, 0x13f, 0x140, 0x149, 0x149, 0x17f, 0x17f, 0x1c4, 0x1cc, 0x1f1, 0x1f3, 0x2b0, 0x36f,
  0x37e, 0x37e, 0x387, 0x387, 0x3d0, 0x3d6, 0x3f0, 0x3f9, 0x587, 0x587, 0x675, 0x678, 0x958, 0x95f, 0x1100, 0x11ff, 0x1d00, 0x1dff, 0x1f00, 0x24ff, 0x2a00, 0x2aff,
  0x2c7c, 0x2c7d, 0x2e80, 0x3001, 0x3003, 0x3004, 0x3008, 0x3020, 0x302a, 0x303f, 0x3099, 0x309f, 0x30ff, 0x30ff, 0x3130, 0x33ff, 0xd800, 0xdfff, 0xe000, 0xffff,
];
// The name of a host in ASCII. Not all rules of UTS 46 are here: names that
// need more are refused.
function __asciiHost(s: string): string {
  let name = "";
  for (const c of s) {
    const p = c.codePointAt(0)!;
    if (p === 0xad) continue;
    if (p === 0x3002) { name += "."; continue; }
    // The same letters, twice as wide.
    if (p > 0xff00 && p < 0xff5f) { name += String.fromCharCode(p - 0xfee0); continue; }
    let refused = p >= 0x10000 && !(p >= 0x1f300 && p < 0x1fb00) && !(p >= 0x20000 && p < 0x2f800);
    for (let i = 0; i < __HOST_REFUSED.length; i += 2) if (p >= __HOST_REFUSED[i] && p <= __HOST_REFUSED[i + 1]) refused = true;
    if (refused) throw new TypeError("this name of a host is not supported yet: " + s);
    name += c;
  }
  return name.toLowerCase().split(".").map(__punycode).join(".");
}
function __hostOf(s: string, special: boolean): string | null {
  if (s.charAt(0) === "[") return s.charAt(s.length - 1) === "]" ? __hostV6(s.slice(1, s.length - 1)) : null;
  let text = special ? __percentDecode(s) : s;
  if (special && !__onlyAscii(text)) text = __asciiHost(text);
  const bad = special ? __IN_DOMAIN : __IN_HOST;
  for (let i = 0; i < text.length; i++) {
    const c = text.charCodeAt(i);
    if (c < 128 && (__URL_BITS[c] & bad) !== 0) return null;
  }
  if (!special) return __percentEncode(text, __IN_ANY);
  const name = text.toLowerCase();
  if (name === "") return null;
  const parts = name.split(".");
  if (parts.length > 1 && parts[parts.length - 1] === "") parts.pop();
  if (!__isNumeric(parts[parts.length - 1])) return name;
  if (parts.length > 4) return null;
  let v = 0;
  for (let i = 0; i < parts.length; i++) {
    const p = __hostNumber(parts[i]), last = i === parts.length - 1;
    if (p < 0 || p >= (last ? Math.pow(256, 5 - parts.length) : 256)) return null;
    v += last ? p : p * Math.pow(256, 3 - i);
  }
  return Math.floor(v / 16777216) + "." + Math.floor(v / 65536) % 256 + "." + Math.floor(v / 256) % 256 + "." + v % 256;
}

class __UrlParts {
  scheme: string = "";
  user: string = "";
  password: string = "";
  host: string | null = null;
  port: number = -1;
  // The path of `mailto:x`, which is not a list.
  opaque: string | null = null;
  path: string[] = [];
  query: string | null = null;
  fragment: string | null = null;

  special(): boolean { return __portOf(this.scheme) > -2; }

  from(b: __UrlParts): void {
    this.scheme = b.scheme;
    this.user = b.user;
    this.password = b.password;
    this.host = b.host;
    this.port = b.port;
    this.opaque = b.opaque;
    this.path = b.path.slice();
    this.query = b.query;
  }

  shorten(): void {
    if (this.scheme === "file" && this.path.length === 1 && __isDrive(this.path[0], true) && this.path[0].charAt(1) === ":") return;
    this.path.pop();
  }

  setQuery(s: string): void { this.query = __percentEncode(s, this.special() ? __IN_SPECIAL_QUERY : __IN_QUERY); }

  // Where the query of `s` starts, or its end; the query is taken.
  beforeQuery(s: string): string {
    const at = s.indexOf("?");
    if (at < 0) return s;
    this.setQuery(s.slice(at + 1));
    return s.slice(0, at);
  }

  // The parts of a path without its first slash.
  segments(s: string): void {
    const special = this.special();
    let from = 0;
    for (let i = 0; i <= s.length; i++) {
      const last = i === s.length;
      const c = last ? 47 : s.charCodeAt(i);
      if (c !== 47 && !(special && c === 92)) continue;
      let part = s.slice(from, i);
      const first = __codeAt(part, 0);
      from = i + 1;
      const dots = part.length > 6 || (first !== 46 && first !== 37) ? "" : part.toLowerCase().replaceAll("%2e", ".");
      if (dots === "..") {
        this.shorten();
        if (last) this.path.push("");
      } else if (dots === ".") {
        if (last) this.path.push("");
      } else {
        if (this.scheme === "file" && this.path.length === 0 && __isDrive(part, true)) part = part.charAt(0) + ":";
        this.path.push(__percentEncode(part, __IN_PATH));
      }
    }
  }

  // A path that comes after a host, and the query.
  pathStart(rest: string): void {
    const s = this.beforeQuery(rest);
    const slash = s.charAt(0) === "/" || (this.special() && s.charAt(0) === "\\");
    if (slash) this.segments(s.slice(1));
    else if (s !== "" || this.special()) this.segments(s);
  }

  setPort(s: string): boolean {
    if (s === "") { this.port = -1; return true; }
    let v = 0;
    for (let i = 0; i < s.length; i++) {
      if (!__isDigit(s.charCodeAt(i))) return false;
      v = v * 10 + s.charCodeAt(i) - 48;
      if (v > 65535) return false;
    }
    this.port = v === __portOf(this.scheme) ? -1 : v;
    return true;
  }

  // Where the host ends in `s`, which can have a port.
  static colon(s: string): number {
    let inside = false;
    for (let i = 0; i < s.length; i++) {
      const c = s.charCodeAt(i);
      if (c === 91) inside = true;
      else if (c === 93) inside = false;
      else if (c === 58 && !inside) return i;
    }
    return -1;
  }

  authority(rest: string): boolean {
    const special = this.special();
    let end = 0;
    while (end < rest.length) {
      const c = rest.charCodeAt(end);
      if (c === 47 || c === 63 || (special && c === 92)) break;
      end++;
    }
    let s = rest.slice(0, end);
    const at = s.lastIndexOf("@");
    if (at >= 0) {
      const who = s.slice(0, at), colon = who.indexOf(":");
      this.user = __percentEncode(colon < 0 ? who : who.slice(0, colon), __IN_USER);
      this.password = colon < 0 ? "" : __percentEncode(who.slice(colon + 1), __IN_USER);
      s = s.slice(at + 1);
      if (s === "") return false;
    }
    const colon = __UrlParts.colon(s), name = colon < 0 ? s : s.slice(0, colon);
    if (name === "" && (special || colon >= 0)) return false;
    this.host = name === "" ? "" : __hostOf(name, special);
    if (this.host === null || (colon >= 0 && !this.setPort(s.slice(colon + 1)))) return false;
    this.pathStart(rest.slice(end));
    return true;
  }

  file(rest: string, base: __UrlParts | null): boolean {
    this.scheme = "file";
    this.host = "";
    const slash = (i: number): boolean => rest.charAt(i) === "/" || rest.charAt(i) === "\\";
    const from = base !== null && base.scheme === "file" ? base : null;
    if (slash(0) && slash(1)) {
      let end = 2;
      while (end < rest.length && !slash(end) && rest.charAt(end) !== "?") end++;
      const name = rest.slice(2, end);
      if (__isDrive(name, true)) { this.segments(this.beforeQuery(rest.slice(2))); return true; }
      if (name !== "") {
        const host = __hostOf(name, true);
        if (host === null) return false;
        this.host = host === "localhost" ? "" : host;
      }
      this.pathStart(rest.slice(end));
      return true;
    }
    if (slash(0)) {
      if (from !== null) {
        this.host = from.host;
        if (!__isDrive(rest.slice(1), false) && from.path.length > 0 && __isDrive(from.path[0], true) && from.path[0].charAt(1) === ":") this.path.push(from.path[0]);
      }
      this.segments(this.beforeQuery(rest.slice(1)));
      return true;
    }
    if (from !== null) {
      this.host = from.host;
      this.path = from.path.slice();
      this.query = from.query;
      if (rest === "") return true;
      this.query = null;
      const s = this.beforeQuery(rest);
      if (rest.charAt(0) === "?") return true;
      if (__isDrive(rest, false)) this.path = []; else this.shorten();
      this.segments(s);
      return true;
    }
    this.segments(this.beforeQuery(rest));
    return true;
  }

  relative(rest: string, base: __UrlParts): boolean {
    this.scheme = base.scheme;
    const special = this.special();
    const slash = (i: number): boolean => rest.charAt(i) === "/" || (special && rest.charAt(i) === "\\");
    if (slash(0) && slash(1)) {
      let i = 2;
      while (special && slash(i)) i++;
      return this.authority(rest.slice(i));
    }
    this.from(base);
    if (rest === "") return true;
    this.query = null;
    const s = this.beforeQuery(rest);
    if (slash(0)) { this.path = []; this.segments(s.slice(1)); return true; }
    if (rest.charAt(0) === "?") return true;
    this.shorten();
    this.segments(s);
    return true;
  }

  parse(input: string, base: __UrlParts | null): boolean {
    let from = 0, to = input.length;
    while (from < to && input.charCodeAt(from) <= 32) from++;
    while (to > from && input.charCodeAt(to - 1) <= 32) to--;
    let s = __withoutTabs(input.slice(from, to));
    const hash = s.indexOf("#");
    if (hash >= 0) {
      this.fragment = __percentEncode(s.slice(hash + 1), __IN_FRAGMENT);
      s = s.slice(0, hash);
    }
    let end = 0;
    if (__isAlpha(__codeAt(s, 0))) {
      end = 1;
      while (end < s.length && (__isAlpha(s.charCodeAt(end)) || __isDigit(s.charCodeAt(end)) || "+-.".includes(s.charAt(end)))) end++;
    }
    if (end === 0 || s.charAt(end) !== ":") {
      if (base === null) return false;
      if (base.opaque !== null) {
        if (s !== "" || hash < 0) return false;
        this.from(base);
        return true;
      }
      return base.scheme === "file" ? this.file(s, base) : this.relative(s, base);
    }
    this.scheme = s.slice(0, end).toLowerCase();
    const rest = s.slice(end + 1);
    if (this.scheme === "file") return this.file(rest, base);
    if (this.special()) {
      if (base !== null && base.scheme === this.scheme && !rest.startsWith("//")) return this.relative(rest, base);
      let i = 0;
      while (rest.charAt(i) === "/" || rest.charAt(i) === "\\") i++;
      return this.authority(rest.slice(i));
    }
    if (rest.startsWith("//")) return this.authority(rest.slice(2));
    if (rest.startsWith("/")) { this.segments(this.beforeQuery(rest.slice(1))); return true; }
    const path = this.beforeQuery(rest);
    // A space at its end would be lost.
    const space = path.endsWith(" ") && (this.query !== null || hash >= 0);
    this.opaque = __percentEncode(space ? path.slice(0, path.length - 1) : path, __IN_ANY) + (space ? "%20" : "");
    return true;
  }

  pathText(): string { return this.opaque !== null ? this.opaque : this.path.length === 0 ? "" : "/" + this.path.join("/"); }
  hostText(): string { return (this.host ?? "") + (this.port < 0 ? "" : ":" + this.port); }

  text(): string {
    let s = this.scheme + ":";
    if (this.host !== null) {
      s += "//";
      if (this.user !== "" || this.password !== "") s += this.user + (this.password === "" ? "" : ":" + this.password) + "@";
      s += this.hostText();
    } else if (this.opaque === null && this.path.length > 1 && this.path[0] === "") s += "/.";
    s += this.pathText();
    if (this.query !== null) s += "?" + this.query;
    if (this.fragment !== null) s += "#" + this.fragment;
    return s;
  }
}

class URL {
  #parts: __UrlParts = new __UrlParts();
  #params: URLSearchParams | null = null;

  constructor(url: unknown, base?: unknown) {
    const text = __text(url);
    let from: __UrlParts | null = null;
    if (base !== undefined) {
      from = new __UrlParts();
      if (!from.parse(__text(base), null)) __urlFail(text);
    }
    if (!this.#parts.parse(text, from)) __urlFail(text);
  }

  get href(): string { return this.#parts.text(); }
  set href(to: unknown) {
    const parts = new __UrlParts();
    if (!parts.parse(__text(to), null)) __urlFail(__text(to));
    this.#parts = parts;
    this.#fill();
  }
  get origin(): string {
    const p = this.#parts;
    if (__portOf(p.scheme) > 0) return p.scheme + "://" + p.hostText();
    if (p.scheme === "blob" && p.opaque !== null) {
      const inner = new __UrlParts();
      if (inner.parse(p.opaque, null) && (inner.scheme === "http" || inner.scheme === "https")) return inner.scheme + "://" + inner.hostText();
    }
    return "null";
  }
  get protocol(): string { return this.#parts.scheme + ":"; }
  set protocol(to: unknown) {
    const p = this.#parts, text = __withoutTabs(__text(to)), end = text.indexOf(":");
    const s = (end < 0 ? text : text.slice(0, end)).toLowerCase();
    if (!__isAlpha(__codeAt(s, 0))) return;
    for (let i = 1; i < s.length; i++) if (!__isAlpha(s.charCodeAt(i)) && !__isDigit(s.charCodeAt(i)) && !"+-.".includes(s.charAt(i))) return;
    if (p.special() !== __portOf(s) > -2) return;
    if (s === "file" && (p.user !== "" || p.password !== "" || p.port >= 0)) return;
    if (p.scheme === "file" && p.host === "") return;
    p.scheme = s;
    if (p.port === __portOf(s)) p.port = -1;
  }
  #hasNoUser(): boolean { const p = this.#parts; return p.host === null || p.host === "" || p.scheme === "file"; }
  get username(): string { return this.#parts.user; }
  set username(to: unknown) { if (!this.#hasNoUser()) this.#parts.user = __percentEncode(__text(to), __IN_USER); }
  get password(): string { return this.#parts.password; }
  set password(to: unknown) { if (!this.#hasNoUser()) this.#parts.password = __percentEncode(__text(to), __IN_USER); }

  #setHost(to: string, withPort: boolean): void {
    const p = this.#parts;
    if (p.opaque !== null) return;
    let s = __withoutTabs(to), end = 0;
    const special = p.special();
    while (end < s.length && !"/?#".includes(s.charAt(end)) && !(special && s.charAt(end) === "\\")) end++;
    s = s.slice(0, end);
    const colon = p.scheme === "file" ? -1 : __UrlParts.colon(s);
    // A host name has no port.
    if (colon >= 0 && !withPort) return;
    const name = colon < 0 ? s : s.slice(0, colon);
    if (name === "") {
      if (p.host === null || colon >= 0 || (special && p.scheme !== "file") || p.user !== "" || p.password !== "" || p.port >= 0) return;
      p.host = "";
      return;
    }
    const host = __hostOf(name, special);
    if (host === null) return;
    p.host = p.scheme === "file" && host === "localhost" ? "" : host;
    if (colon >= 0) this.#digits(s.slice(colon + 1));
  }
  // The digits at the start are the port.
  #digits(s: string): void {
    let n = 0;
    while (n < s.length && __isDigit(s.charCodeAt(n))) n++;
    if (n > 0) this.#parts.setPort(s.slice(0, n));
  }
  get host(): string { return this.#parts.hostText(); }
  set host(to: unknown) { this.#setHost(__text(to), true); }
  get hostname(): string { return this.#parts.host ?? ""; }
  set hostname(to: unknown) { this.#setHost(__text(to), false); }
  get port(): string { return this.#parts.port < 0 ? "" : "" + this.#parts.port; }
  set port(to: unknown) {
    if (this.#hasNoUser()) return;
    const s = __withoutTabs(__text(to));
    if (__text(to) === "") this.#parts.port = -1; else this.#digits(s);
  }
  get pathname(): string { return this.#parts.pathText(); }
  set pathname(to: unknown) {
    const p = this.#parts;
    if (p.opaque !== null) return;
    const s = __withoutTabs(__text(to));
    p.path = [];
    const slash = s.charAt(0) === "/" || (p.special() && s.charAt(0) === "\\");
    if (s !== "" || p.special() || p.host === null) p.segments(slash ? s.slice(1) : s);
  }
  get search(): string { const q = this.#parts.query; return q === null || q === "" ? "" : "?" + q; }
  set search(to: unknown) {
    const s = __text(to);
    if (s === "") this.#parts.query = null; else this.#parts.setQuery(__withoutTabs(s.startsWith("?") ? s.slice(1) : s));
    this.#fill();
  }
  get searchParams(): URLSearchParams {
    let p = this.#params;
    if (p === null) {
      p = this.#params = new URLSearchParams(this.#parts.query ?? "");
      p.__url = this;
    }
    return p;
  }
  get hash(): string { const f = this.#parts.fragment; return f === null || f === "" ? "" : "#" + f; }
  set hash(to: unknown) {
    const s = __text(to);
    this.#parts.fragment = s === "" ? null : __percentEncode(__withoutTabs(s.startsWith("#") ? s.slice(1) : s), __IN_FRAGMENT);
  }

  // The query and what `searchParams` gave follow each other.
  #fill(): void { if (this.#params !== null) this.#params.__read(this.#parts.query ?? ""); }
  __fromParams(query: string): void { this.#parts.query = query === "" ? null : query; }

  toString(): string { return this.href; }
  toJSON(): string { return this.href; }
}
function __URL_canParse(url: unknown, base?: unknown): boolean { return __URL_parse(url, base) !== null; }
function __URL_parse(url: unknown, base?: unknown): URL | null {
  try { return new URL(url, base); } catch (e) {
    if (e instanceof __UrlError) return null;
    throw e;
  }
}
function __showUrl(u: URL): [string, unknown][] {
  return [["href", u.href], ["origin", u.origin], ["protocol", u.protocol], ["username", u.username], ["password", u.password], ["host", u.host], ["hostname", u.hostname],
    ["port", u.port], ["pathname", u.pathname], ["search", u.search], ["searchParams", u.searchParams], ["hash", u.hash]];
}

function __formEncode(s: string): string {
  const out = __percentEncode(s, __IN_FORM);
  return s.includes(" ") ? out.replaceAll("%20", "+") : out;
}

class __ParamPairs extends __Iterator<[string, string]> {
  __of: string[];
  __at: number = -2;
  constructor(of: string[]) { super(); this.__of = of; }
  __more(): boolean { this.__at += 2; return this.__at < this.__of.length; }
  __value(): [string, string] { return [this.__of[this.__at], this.__of[this.__at + 1]]; }
}
// The keys, or the values for `by` = 1.
class __ParamParts extends __Iterator<string> {
  __of: string[];
  __at: number;
  constructor(of: string[], by: number) { super(); this.__of = of; this.__at = by - 2; }
  __more(): boolean { this.__at += 2; return this.__at < this.__of.length; }
  __value(): string { return this.__of[this.__at]; }
}

class URLSearchParams extends __Iterable<[string, string]> {
  // Each name, and its value after it.
  __list: string[] = [];
  __url: URL | null = null;

  constructor(from?: unknown) {
    super();
    if (from === undefined || from === null) return;
    const kind = __kind(from);
    if (from instanceof URLSearchParams) { for (const s of from.__list) this.__list.push(s); return; }
    if (kind < 5) {
      const s = __wellFormed(__text(from));
      this.__read(s.startsWith("?") ? s.slice(1) : s);
      return;
    }
    if (kind === 6 || (kind === 7 && !__isRecord(from) && __typeName(from) !== "")) {
      for (const pair of __itemsOf(from)) {
        let two: unknown[] = [];
        if (__kind(pair) > 5) two = __itemsOf(pair);
        if (two.length !== 2) throw new TypeError("Each query pair must be an iterable [name, value] tuple");
        this.__list.push(__wellFormed(__text(two[0])));
        this.__list.push(__wellFormed(__text(two[1])));
      }
      return;
    }
    for (const [k, v] of __entriesOf(from)) { this.__list.push(__wellFormed(k)); this.__list.push(__wellFormed(__text(v))); }
  }

  __read(query: string): void {
    this.__list.splice(0, this.__list.length);
    for (const part of query.split("&")) {
      if (part === "") continue;
      const at = part.indexOf("="), k = at < 0 ? part : part.slice(0, at), v = at < 0 ? "" : part.slice(at + 1);
      this.__list.push(__percentDecode(k.replaceAll("+", " ")));
      this.__list.push(__percentDecode(v.replaceAll("+", " ")));
    }
  }
  __changed(): void { if (this.__url !== null) this.__url.__fromParams(this.toString()); }

  get size(): number { return this.__list.length / 2; }
  append(name: unknown, value: unknown): void {
    this.__list.push(__wellFormed(__text(name)));
    this.__list.push(__wellFormed(__text(value)));
    this.__changed();
  }
  delete(name: unknown, value?: unknown): void {
    const list = this.__list, key = __wellFormed(__text(name));
    for (let i = list.length - 2; i >= 0; i -= 2) if (list[i] === key && (value === undefined || list[i + 1] === __text(value))) list.splice(i, 2);
    this.__changed();
  }
  get(name: unknown): string | null {
    const list = this.__list, key = __wellFormed(__text(name));
    for (let i = 0; i < list.length; i += 2) if (list[i] === key) return list[i + 1];
    return null;
  }
  getAll(name: unknown): string[] {
    const list = this.__list, key = __wellFormed(__text(name)), out: string[] = [];
    for (let i = 0; i < list.length; i += 2) if (list[i] === key) out.push(list[i + 1]);
    return out;
  }
  has(name: unknown, value?: unknown): boolean {
    const list = this.__list, key = __wellFormed(__text(name));
    for (let i = 0; i < list.length; i += 2) if (list[i] === key && (value === undefined || list[i + 1] === __text(value))) return true;
    return false;
  }
  set(name: unknown, value: unknown): void {
    const list = this.__list, key = __wellFormed(__text(name));
    const to = __wellFormed(__text(value));
    let found = false;
    for (let i = 0; i < list.length; i += 2) {
      if (list[i] !== key) continue;
      if (found) { list.splice(i, 2); i -= 2; } else list[i + 1] = to;
      found = true;
    }
    if (!found) { list.push(key); list.push(to); }
    this.__changed();
  }
  sort(): void {
    const list = this.__list, pairs: [string, string][] = [];
    for (let i = 0; i < list.length; i += 2) pairs.push([list[i], list[i + 1]]);
    pairs.sort((a, b) => a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0);
    for (let i = 0; i < pairs.length; i++) { list[2 * i] = pairs[i][0]; list[2 * i + 1] = pairs[i][1]; }
    this.__changed();
  }
  forEach(f: (value: string, name: string, all: URLSearchParams) => void): void {
    const list = this.__list;
    for (let i = 0; i < list.length; i += 2) f(list[i + 1], list[i], this);
  }
  keys(): __Iterator<string> { return new __ParamParts(this.__list, 0); }
  values(): __Iterator<string> { return new __ParamParts(this.__list, 1); }
  entries(): __Iterator<[string, string]> { return new __ParamPairs(this.__list); }
  [Symbol.iterator](): __Iterator<[string, string]> { return new __ParamPairs(this.__list); }
  toString(): string {
    const list = this.__list;
    let s = "";
    for (let i = 0; i < list.length; i += 2) s += (i === 0 ? "" : "&") + __formEncode(list[i]) + "=" + __formEncode(list[i + 1]);
    return s;
  }
}
