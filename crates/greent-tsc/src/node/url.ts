import { resolve as resolvePath } from "node:path";
import { parse as parseQuery, stringify as stringifyQuery } from "node:querystring";

export { URL, URLSearchParams };

class UrlError extends TypeError {
  code: string;
  constructor(message: string, code: string) { super(message); this.code = code; }
}

export function fileURLToPath(url: string | URL): string {
  const u = typeof url === "string" ? new URL(url) : url;
  if (u.protocol !== "file:") throw new UrlError("The URL must be of scheme file", "ERR_INVALID_URL_SCHEME");
  if (u.hostname !== "") throw new UrlError("File URL host must be \"localhost\" or empty on " + process.platform, "ERR_INVALID_FILE_URL_HOST");
  if (u.pathname.toLowerCase().includes("%2f")) throw new UrlError("File URL path must not include encoded / characters", "ERR_INVALID_FILE_URL_PATH");
  return decodeURIComponent(u.pathname);
}

export function pathToFileURL(path: string): URL {
  let to = resolvePath(path);
  if (path.endsWith("/") && !to.endsWith("/")) to += "/";
  const u = new URL("file:///");
  u.pathname = to.replaceAll("%", "%25").replaceAll("\\", "%5C").replaceAll("\n", "%0A").replaceAll("\r", "%0D").replaceAll("\t", "%09");
  return u;
}

// What `parse` gives, as Node had it before `URL`.
const SLASHED: string[] = ["http:", "https:", "ftp:", "gopher:", "file:", "ws:", "wss:"];
const ESCAPED: string = "\t\n\r \"'<>\\^`{|}";

// A program can delete the properties.
export class Url {
  protocol?: string | null = null;
  slashes?: boolean | null = null;
  auth?: string | null = null;
  host?: string | null = null;
  port?: string | null = null;
  hostname?: string | null = null;
  hash?: string | null = null;
  search?: string | null = null;
  query?: any = null;
  pathname?: string | null = null;
  path?: string | null = null;
  href?: string | null = null;
  __lacks(): void { }

  parse(given: any, query?: boolean, host?: boolean): this {
    if (typeof given !== "string") throw new UrlTypeError("The \"url\" argument must be of type string. Received " + received(given));
    // Backslashes before the query are slashes.
    const cut = given.search(/[?#]/);
    let rest = (cut < 0 ? given.replace(/\\/g, "/") : given.slice(0, cut).replace(/\\/g, "/") + given.slice(cut)).trim();
    // What has neither a hash nor an `@` is common, and simple.
    const simple = !rest.includes("#") && !rest.includes("@") && !host ? /^(\/\/?(?!\/)[^?\s]*)(\?[^\s]*)?$/.exec(rest) : null;
    if (simple !== null) {
      this.path = this.href = rest;
      this.pathname = simple[1] ?? null;
      const search = simple[2];
      if (search !== undefined) {
        this.search = search;
        this.query = query ? parseQuery(search.slice(1)) : search.slice(1);
      } else if (query) {
        this.search = null;
        this.query = parseQuery("");
      }
      return this;
    }
    const scheme = /^[a-z0-9.+-]+:/i.exec(rest), proto = scheme === null ? "" : scheme[0]!, lower = proto.toLowerCase();
    if (proto !== "") {
      this.protocol = lower;
      rest = rest.slice(proto.length);
    }
    let slashes = false;
    if (host || proto !== "" || /^\/\/[^@/]+@[^@/]+/.test(rest)) {
      slashes = rest.startsWith("//");
      if (slashes && lower !== "javascript:") {
        rest = rest.slice(2);
        this.slashes = true;
      }
    }
    if (lower !== "javascript:" && (slashes || (proto !== "" && !SLASHED.includes(lower)))) {
      let end = -1, at = -1, odd = -1;
      for (let i = 0; i < rest.length && end < 0; i++) {
        const c = rest[i];
        if (c === "/" || c === "?" || c === "#") end = i;
        else if (c === "@") { at = i; odd = -1; }
        else if (odd < 0 && ("\t\n\r \"%';<>\\^`{|}").includes(c)) odd = i;
      }
      const stop = odd >= 0 ? odd : end >= 0 ? end : rest.length;
      if (at >= 0) this.auth = decodeURIComponent(rest.slice(0, at));
      this.host = rest.slice(at + 1, stop);
      rest = rest.slice(stop);
      this.parseHost();
      const name = this.hostname ?? "";
      if (name.startsWith("[") && name.endsWith("]")) {
        if (!/^\[[0-9a-fA-F:.%]+\]$/.test(name)) throw new UrlArgError("Invalid URL", "ERR_INVALID_URL", given);
      } else if (/[\0\t\n\r #%/:<>?@[\\\]^|]/.test(name)) {
        throw new UrlArgError("Invalid URL", "ERR_INVALID_URL", given);
      }
      let known = name.length > 255 ? "" : name.toLowerCase();
      if (/[^\x00-\x7f]/.test(known)) known = new URL("http://" + known).hostname;
      this.hostname = known;
      this.host = known + (this.port !== null ? ":" + this.port : "");
      if (name.startsWith("[")) {
        this.hostname = known.slice(1, -1);
        if (rest[0] !== "/") rest = "/" + rest;
      }
    }
    if (lower !== "javascript:") {
      let out = "";
      for (const c of rest) out += ESCAPED.includes(c) ? c === "'" ? "%27" : encodeURIComponent(c) : c;
      rest = out;
    }
    const hash = rest.indexOf("#");
    if (hash >= 0) this.hash = rest.slice(hash);
    const ask = rest.indexOf("?"), asks = ask >= 0 && (hash < 0 || ask < hash);
    if (asks) {
      const search = hash < 0 ? rest.slice(ask) : rest.slice(ask, hash);
      this.search = search;
      this.query = query ? parseQuery(search.slice(1)) : search.slice(1);
    } else if (query) {
      this.search = null;
      this.query = parseQuery("");
    }
    const first = asks ? ask : hash;
    if (first < 0) { if (rest.length > 0) this.pathname = rest; } else if (first > 0) this.pathname = rest.slice(0, first);
    if (SLASHED.includes(lower) && this.hostname && !this.pathname) this.pathname = "/";
    if (this.pathname !== null || this.search !== null) this.path = (this.pathname ?? "") + (this.search ?? "");
    this.href = this.format();
    return this;
  }

  format(): string { return formatted(this); }

  parseHost(): void {
    let host = this.host ?? "";
    const port = /:([0-9]*)$/.exec(host);
    if (port !== null) {
      if (port[1] !== "") this.port = port[1] ?? null;
      host = host.slice(0, host.length - port[0]!.length);
    } else if (/:[^\]:]*$/.test(host) && !host.endsWith("]")) {
      throw new UrlArgError("The argument 'url' " + this.protocol + "//" + host + ". Received 'Invalid port in url'", "ERR_INVALID_ARG_VALUE", host);
    }
    if (host !== "" || port === null) this.hostname = host;
  }

  // The host of `a:x@b/c`, with what is before the `@`.
  named(host: string): void {
    const at = host.indexOf("@");
    if (at > 0) this.auth = host.slice(0, at);
    this.host = this.hostname = at > 0 ? host.slice(at + 1) : host;
  }

  resolve(to: string): string { return this.resolveObject(parse(to, false, true)).format(); }

  resolveObject(to: any): Url {
    const r: Url = typeof to === "string" ? new Url().parse(to, false, true) : to, out = new Url();
    for (const k of KEYS) (out as any)[k] = (this as any)[k];
    out.hash = r.hash;
    if (r.href === "") { out.href = out.format(); return out; }
    if (r.slashes && !r.protocol) {
      for (const k of KEYS) if (k !== "protocol") (out as any)[k] = (r as any)[k];
      if (SLASHED.includes(out.protocol ?? "") && out.hostname && !out.pathname) { out.path = "/"; out.pathname = "/"; }
      out.href = out.format();
      return out;
    }
    const proto = r.protocol ?? "";
    if (proto !== "" && proto !== out.protocol) {
      if (!SLASHED.includes(proto)) {
        for (const k of KEYS) (out as any)[k] = (r as any)[k];
        out.href = out.format();
        return out;
      }
      out.protocol = proto;
      if (!r.host && !/^file:?$/.test(proto)) {
        const parts = (r.pathname ?? "").split("/");
        let first = "";
        while (parts.length > 0 && first === "") first = parts.shift() ?? "";
        r.host = first;
        if (!r.hostname) r.hostname = "";
        if (parts[0] !== "") parts.unshift("");
        if (parts.length < 2) parts.unshift("");
        out.pathname = parts.join("/");
      } else {
        out.pathname = r.pathname;
      }
      out.search = r.search;
      out.query = r.query;
      out.host = r.host || "";
      out.auth = r.auth;
      out.hostname = r.hostname || r.host;
      out.port = r.port;
      if (out.pathname || out.search) out.path = (out.pathname || "") + (out.search || "");
      out.slashes = out.slashes || r.slashes;
      out.href = out.format();
      return out;
    }
    const from = (out.pathname ?? "").startsWith("/"), absolute = !!r.host || (r.pathname ?? "").startsWith("/");
    let must = absolute || from || (!!out.host && !!r.pathname);
    const all = must, odd = !!out.protocol && !SLASHED.includes(out.protocol ?? "");
    let parts = out.pathname ? out.pathname.split("/") : [];
    const more = r.pathname ? r.pathname.split("/") : [];
    // The first part of the path of `a:b/c` is its host.
    if (odd) {
      out.hostname = "";
      out.port = null;
      const own = out.host ?? "";
      if (own !== "") { if (parts[0] === "") parts[0] = own; else parts.unshift(own); }
      out.host = "";
      if (r.protocol) {
        r.hostname = null;
        r.port = null;
        out.auth = null;
        const its = r.host ?? "";
        if (its !== "") { if (more[0] === "") more[0] = its; else more.unshift(its); }
        r.host = null;
      }
      must = must && (more[0] === "" || parts[0] === "");
    }
    const other = (): void => { if (r.auth !== null || r.host) out.auth = r.auth; };
    if (absolute) {
      if (r.host || r.host === "") { if (out.host !== r.host) out.auth = null; out.host = r.host; out.port = r.port; }
      if (r.hostname || r.hostname === "") { if (out.hostname !== r.hostname) out.auth = null; out.hostname = r.hostname; }
      other();
      out.search = r.search;
      out.query = r.query;
      parts = more;
    } else if (more.length > 0) {
      parts.pop();
      parts = parts.concat(more);
      out.search = r.search;
      out.query = r.query;
    } else if (r.search !== null && r.search !== undefined) {
      if (odd) {
        out.named(parts.shift() ?? "");
      }
      out.search = r.search;
      out.query = r.query;
      if (out.pathname !== null || out.search !== null) out.path = (out.pathname || "") + (out.search || "");
      out.href = out.format();
      return out;
    }
    if (parts.length === 0) {
      out.pathname = null;
      out.path = out.search ? "/" + out.search : null;
      out.href = out.format();
      return out;
    }
    let last = parts[parts.length - 1];
    const slash = ((!!out.host || !!r.host || parts.length > 1) && (last === "." || last === "..")) || last === "";
    let up = 0;
    for (let i = parts.length - 1; i >= 0; i--) {
      last = parts[i];
      if (last === ".") parts.splice(i, 1);
      else if (last === "..") { parts.splice(i, 1); up++; } else if (up > 0) { parts.splice(i, 1); up--; }
    }
    if (!must && !all) for (; up > 0; up--) parts.unshift("..");
    if (must && parts[0] !== "" && !(parts[0] ?? "").startsWith("/")) parts.unshift("");
    if (slash && !parts.join("/").endsWith("/")) parts.push("");
    const rooted = parts[0] === "" || (parts[0] ?? "").startsWith("/");
    if (odd) {
      out.named(rooted ? "" : parts.shift() ?? "");
    }
    must = must || (!!out.host && parts.length > 0);
    if (must && !rooted) parts.unshift("");
    if (parts.length === 0) { out.pathname = null; out.path = null; } else out.pathname = parts.join("/");
    if (out.pathname !== null || out.search !== null) out.path = (out.pathname || "") + (out.search || "");
    out.auth = r.auth || out.auth;
    out.slashes = out.slashes || r.slashes;
    out.href = out.format();
    return out;
  }
}
const KEYS: string[] = ["protocol", "slashes", "auth", "host", "port", "hostname", "hash", "search", "query", "pathname", "path", "href"];

class UrlTypeError extends TypeError {
  code: string = "ERR_INVALID_ARG_TYPE";
}
class UrlArgError extends TypeError {
  code: string;
  input: string;
  constructor(message: string, code: string, input: string) { super(message); this.code = code; this.input = input; }
}
function received(x: any): string {
  if (x === null || x === undefined) return String(x);
  if (typeof x === "function") return "function " + x.name;
  if (typeof x === "object") return "an instance of " + (x.constructor?.name ?? "Object");
  return "type " + typeof x + " (" + String(x) + ")";
}

function formatted(u: any): string {
  let auth: string = u.auth || "", protocol: string = u.protocol || "", pathname: string = u.pathname || "", hash: string = u.hash || "", host = "", query = "";
  if (auth) auth = encodeURIComponent(auth).replaceAll("%3A", ":") + "@";
  if (u.host) host = auth + u.host;
  else if (u.hostname) {
    host = auth + (u.hostname.includes(":") && !(u.hostname[0] === "[" && u.hostname.endsWith("]")) ? "[" + u.hostname + "]" : u.hostname);
    if (u.port) host += ":" + u.port;
  }
  if (u.query !== null && typeof u.query === "object") query = stringifyQuery(u.query);
  let search: string = u.search || (query ? "?" + query : "");
  if (protocol && !protocol.endsWith(":")) protocol += ":";
  pathname = pathname.replaceAll("#", "%23").replaceAll("?", "%3F");
  if (u.slashes || SLASHED.includes(protocol)) {
    if (u.slashes || host) {
      if (pathname && !pathname.startsWith("/")) pathname = "/" + pathname;
      host = "//" + host;
    } else if (protocol === "file:") {
      host = "//";
    }
  }
  search = search.replaceAll("#", "%23");
  if (hash && !hash.startsWith("#")) hash = "#" + hash;
  if (search && !search.startsWith("?")) search = "?" + search;
  return protocol + host + pathname + search + hash;
}

export function parse(url: any, query?: boolean, host?: boolean): Url { return url instanceof Url ? url : new Url().parse(url, query, host); }

type Parts = { auth?: boolean; fragment?: boolean; search?: boolean; unicode?: boolean };
export function format(url: any, options?: Parts): string {
  if (typeof url === "string") return new Url().parse(url).format();
  if (url instanceof URL) {
    const auth = options?.auth !== false && (url.username !== "" || url.password !== "") ? url.username + (url.password !== "" ? ":" + url.password : "") + "@" : "";
    return url.protocol + (url.host !== "" || url.protocol === "file:" ? "//" : "") + auth + url.host + url.pathname + (options?.search !== false ? url.search : "") + (options?.fragment !== false ? url.hash : "");
  }
  if (typeof url !== "object" || url === null) throw new UrlTypeError("The \"urlObject\" argument must be one of type object or string. Received " + received(url));
  return formatted(url);
}
export function resolve(from: string, to: string): string { return parse(from, false, true).resolve(to); }
export function resolveObject(from: any, to: any): any { return from ? parse(from, false, true).resolveObject(to) : to; }

export function urlToHttpOptions(url: URL): any {
  const out: any = Object.create(null);
  out.protocol = url.protocol;
  out.hostname = url.hostname.startsWith("[") ? url.hostname.slice(1, -1) : url.hostname;
  out.hash = url.hash;
  out.search = url.search;
  out.pathname = url.pathname;
  out.path = url.pathname + url.search;
  out.href = url.href;
  if (url.port !== "") out.port = Number(url.port);
  if (url.username !== "" || url.password !== "") out.auth = decodeURIComponent(url.username) + ":" + decodeURIComponent(url.password);
  return out;
}
export function domainToASCII(name: string): string { try { return new URL("ws://" + name).hostname; } catch { return ""; } }
