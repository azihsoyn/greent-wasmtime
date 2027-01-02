// `new Function(...names, text)` for a text that is only known as the program
// runs: the text becomes functions that are put together from those here. It
// runs much more slowly than what is compiled. What it does not know (classes,
// generators, `async`, modules) is an error when the function is made.
const $$ev_LATER = { later: true };
const $$ev_PUNCTUATION = [">>>=", "...", "===", "!==", "**=", "<<=", ">>=", ">>>", "&&=", "||=", "??=", "=>", "==", "!=", "<=", ">=", "&&", "||", "??", "?.", "++", "--", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<", ">>", "**", "{", "}", "(", ")", "[", "]", ";", ",", "<", ">", "+", "-", "*", "/", "%", "&", "|", "^", "!", "~", "?", ":", "=", ".", "@", "#"];
const $$ev_WORDS = " break case catch class const continue debugger default delete do else export extends finally for function if import in instanceof new return super switch this throw try typeof var void while with null true false enum ";
const $$ev_LEVELS = { "??": 1, "||": 2, "&&": 3, "|": 4, "^": 5, "&": 6, "==": 7, "!=": 7, "===": 7, "!==": 7, "<": 8, ">": 8, "<=": 8, ">=": 8, "instanceof": 8, "in": 8, "<<": 9, ">>": 9, ">>>": 9, "+": 10, "-": 10, "*": 11, "/": 11, "%": 11, "**": 12 };
function $$ev_not(what) { return new Error("`" + what + "` in a function that is made from a text is not supported here"); }
function $$ev_starts(c) { return (c >= "a" && c <= "z") || (c >= "A" && c <= "Z") || c === "$" || c === "_" || c > "\x7f" && /[\p{L}\p{Nl}]/u.test(c); }
function $$ev_digit(c) { return c >= "0" && c <= "9"; }

// The parts of the text: { t: type, v: value, at, nl: after a line break }.
// Types: "name", "number", "bigint", "string", "regexp", "template", "p" and
// "end". A name written with an escape is never a keyword.
function $$ev_parts(text) {
  const out = [], braces = [], n = text.length;
  let i = 0, nl = false;
  const wrong = (m) => new SyntaxError(m);
  const escape = (strictly) => {
    const c = text[i++];
    if (c === "n") return "\n";
    if (c === "t") return "\t";
    if (c === "r") return "\r";
    if (c === "b") return "\b";
    if (c === "v") return "\v";
    if (c === "f") return "\f";
    if (c === "\r") { if (text[i] === "\n") i++; return ""; }
    if (c === "\n" || c === "\u2028" || c === "\u2029") return "";
    if (c === "x") {
      const h = text.slice(i, i + 2);
      if (!/^[0-9a-fA-F]{2}$/.test(h)) throw wrong("Invalid hexadecimal escape sequence");
      i += 2;
      return String.fromCharCode(parseInt(h, 16));
    }
    if (c === "u") {
      if (text[i] === "{") {
        const end = text.indexOf("}", i), h = text.slice(i + 1, end);
        if (end < 0 || !/^[0-9a-fA-F]+$/.test(h)) throw wrong("Invalid Unicode escape sequence");
        i = end + 1;
        return String.fromCodePoint(parseInt(h, 16));
      }
      const h = text.slice(i, i + 4);
      if (!/^[0-9a-fA-F]{4}$/.test(h)) throw wrong("Invalid Unicode escape sequence");
      i += 4;
      return String.fromCharCode(parseInt(h, 16));
    }
    if (c >= "0" && c <= "7") {
      if (c === "0" && !$$ev_digit(text[i] || "")) return "\0";
      if (strictly) throw wrong("Octal escape sequences are not allowed in template strings");
      let h = c;
      while (h.length < 3 && text[i] >= "0" && text[i] <= "7" && parseInt(h + text[i], 8) < 256) h += text[i++];
      return String.fromCharCode(parseInt(h, 8));
    }
    return c === undefined ? "" : c;
  };
  // From after "`" or "}" up to "${" or "`".
  const template = (at, start) => {
    let v = "";
    const from = i;
    for (;;) {
      if (i >= n) throw wrong("Unterminated template literal");
      const c = text[i];
      if (c === "`" || (c === "$" && text[i + 1] === "{")) {
        const raw = text.slice(from, i).replace(/\r\n?/g, "\n"), last = c === "`";
        i += last ? 1 : 2;
        if (!last) braces.push("`");
        out.push({ t: "template", v, raw, last, start, at, nl });
        return;
      }
      i++;
      if (c === "\\") v += escape(true);
      else if (c === "\r") { if (text[i] === "\n") i++; v += "\n"; } else v += c;
    }
  };
  // Whether "/" begins a regular expression.
  const begins = () => {
    const b = out[out.length - 1];
    if (b === undefined) return true;
    if (b.t === "p") return b.v === ")" ? b.head === true : b.v === "}" ? b.block === true : b.v !== "]" && b.v !== "++" && b.v !== "--";
    if (b.t === "name") return !b.member && !b.escaped && $$ev_WORDS.includes(" " + b.v + " ") && b.v !== "this" && b.v !== "null" && b.v !== "true" && b.v !== "false" && b.v !== "super";
    return b.t === "template" && !b.last;
  };
  const parens = [];
  while (true) {
    const c = text[i];
    if (i >= n) break;
    if (c === "\n" || c === "\r" || c === "\u2028" || c === "\u2029") { nl = true; i++; continue; }
    if (c === " " || c === "\t" || c === "\v" || c === "\f" || c === "\xa0" || c === "\ufeff") { i++; continue; }
    if (c === "/" && text[i + 1] === "/") { while (i < n && text[i] !== "\n" && text[i] !== "\r" && text[i] !== "\u2028" && text[i] !== "\u2029") i++; continue; }
    if (c === "/" && text[i + 1] === "*") {
      const end = text.indexOf("*/", i + 2);
      if (end < 0) throw wrong("Invalid or unexpected token");
      if (/[\n\r\u2028\u2029]/.test(text.slice(i, end))) nl = true;
      i = end + 2;
      continue;
    }
    const at = i, before = out[out.length - 1], member = before !== undefined && before.t === "p" && (before.v === "." || before.v === "?.");
    if ($$ev_starts(c) || c === "\\") {
      let v = "", escaped = false;
      while (i < n) {
        const d = text[i];
        if ($$ev_starts(d) || $$ev_digit(d) || d === "\u200c" || d === "\u200d" || d > "\x7f" && /[\p{M}\p{Nd}\p{Pc}]/u.test(d)) { v += d; i++; } else if (d === "\\" && text[i + 1] === "u") { i++; v += escape(true); escaped = true; } else break;
      }
      if (v === "") throw wrong("Invalid or unexpected token");
      out.push({ t: "name", v, at, nl, member, escaped });
    } else if ($$ev_digit(c) || (c === "." && $$ev_digit(text[i + 1] || ""))) {
      const rest = text.slice(i, i + 400), m = /^(?:0[xX][0-9a-fA-F_]+|0[oO][0-7_]+|0[bB][01_]+)n?/.exec(rest) || /^(?:0|[1-9][0-9_]*)n/.exec(rest) || /^(?:[0-9][0-9_]*(?:\.[0-9_]*)?|\.[0-9_]+)(?:[eE][+-]?[0-9_]+)?/.exec(rest);
      i += m[0].length;
      if (i < n && ($$ev_starts(text[i]) || $$ev_digit(text[i]))) throw wrong("Invalid or unexpected token");
      const plain = m[0].replace(/_/g, "");
      if (plain.endsWith("n") && !/^0[xX]/.test(plain) || /^0[xX].*n$/.test(plain)) out.push({ t: "bigint", v: plain.slice(0, -1), at, nl });
      else out.push({ t: "number", v: /^0[0-7]+$/.test(plain) ? parseInt(plain, 8) : Number(plain), at, nl });
    } else if (c === "\"" || c === "'") {
      let v = "";
      i++;
      for (;;) {
        const from = i;
        while (i < n && text[i] !== c && text[i] !== "\\" && text[i] !== "\n" && text[i] !== "\r") i++;
        v += text.slice(from, i);
        if (i >= n || text[i] === "\n" || text[i] === "\r") throw wrong("Invalid or unexpected token");
        if (text[i++] === c) break;
        v += escape(false);
      }
      out.push({ t: "string", v, at, nl, raw: text.slice(at + 1, i - 1) });
    } else if (c === "`") {
      i++;
      template(at, true);
    } else if (c === "}" && braces[braces.length - 1] === "`") {
      braces.pop();
      i++;
      template(at, false);
    } else if (c === "/" && begins()) {
      let inside = false;
      i++;
      const from = i;
      for (;; i++) {
        const d = text[i];
        if (i >= n || d === "\n" || d === "\r") throw wrong("Invalid regular expression: missing /");
        if (d === "\\") i++;
        else if (d === "[") inside = true;
        else if (d === "]") inside = false;
        else if (d === "/" && !inside) break;
      }
      const source = text.slice(from, i++), flags = i;
      while (i < n && $$ev_starts(text[i])) i++;
      const made = text.slice(flags, i);
      // A wrong pattern is an error of the whole text.
      new RegExp(source, made);
      out.push({ t: "regexp", v: source, flags: made, at, nl });
    } else {
      let v;
      for (const p of $$ev_PUNCTUATION) if (text.startsWith(p, i)) { v = p; break; }
      if (v === undefined) throw wrong("Invalid or unexpected token");
      if (v === "?." && $$ev_digit(text[i + 2] || "")) v = "?";
      i += v.length;
      const part = { t: "p", v, at, nl };
      if (v === "(") parens.push(before !== undefined && before.t === "name" && !before.member && (before.v === "if" || before.v === "while" || before.v === "for" || before.v === "with"));
      if (v === ")") part.head = parens.pop();
      if (v === "{") {
        // A block, and not an object: after a statement's head or end.
        const block = before === undefined || before.t === "p" && (before.v === ")" || before.v === ";" || before.v === "{" && before.block || before.v === "}" && before.block || before.v === "=>") || before.t === "name" && !before.member && (before.v === "else" || before.v === "do" || before.v === "try" || before.v === "finally");
        part.block = block && !(before !== undefined && before.v === "=>");
        braces.push(part.block ? "b" : "o");
      }
      if (v === "}") part.block = braces.pop() === "b";
      out.push(part);
    }
    nl = false;
  }
  out.push({ t: "end", v: "", at: n, nl });
  return out;
}

// A scope while the text is read: the names of one run-time scope, which is an
// array with the scope around it in place 0.
class $$ev_Scope {
  constructor(up, f) {
    this.up = up;
    this.f = f;
    this.names = new Map();
    this.kinds = [""];
    // The scope of `with`, which has the object in place 1.
    this.open = false;
  }
  add(name, kind) {
    const old = this.names.get(name);
    if (old !== undefined) {
      if (kind !== "var" && kind !== "param" && (this.kinds[old] !== "param" || kind !== "function") && !(kind === "function" && (this.kinds[old] === "function" || this.kinds[old] === "var")) || kind === "var" && (this.kinds[old] === "let" || this.kinds[old] === "const")) throw new SyntaxError("Identifier '" + name + "' has already been declared");
      if (kind === "function") this.kinds[old] = kind;
      return old;
    }
    const at = this.kinds.length;
    this.names.set(name, at);
    this.kinds.push(kind);
    return at;
  }
  // A new run-time scope.
  make(up) {
    const env = [up];
    for (let i = 1; i < this.kinds.length; i++) env.push(this.kinds[i] === "let" || this.kinds[i] === "const" ? $$ev_LATER : undefined);
    return env;
  }
}

// How a statement ended: 0 as usual, 1 with `break`, 2 with `continue`, 3 with
// `return`. The label and the value are here.
let $$ev_label = null;
let $$ev_value;

function $$ev_global(name, asked) {
  if (name === "globalThis" || name === "global") return globalThis;
  const own = globalThis[name];
  if (own !== undefined) return own;
  const known = $$ev_globals[name];
  if (known !== undefined) return known();
  if (asked || name in globalThis) return undefined;
  throw new ReferenceError(name + " is not defined");
}
const $$ev_globals = Object.assign(Object.create(null), {
  undefined: () => undefined, NaN: () => NaN, Infinity: () => Infinity, Object: () => Object, Array: () => Array, String: () => String, Number: () => Number, Boolean: () => Boolean, Symbol: () => Symbol, Math: () => Math, JSON: () => JSON,
  Date: () => Date, RegExp: () => RegExp, Map: () => Map, Set: () => Set, WeakMap: () => WeakMap, WeakSet: () => WeakSet, Promise: () => Promise, Error: () => Error, TypeError: () => TypeError, RangeError: () => RangeError,
  SyntaxError: () => SyntaxError, ReferenceError: () => ReferenceError, EvalError: () => EvalError, URIError: () => URIError, parseInt: () => parseInt, parseFloat: () => parseFloat, isNaN: () => isNaN, isFinite: () => isFinite,
  encodeURIComponent: () => encodeURIComponent, decodeURIComponent: () => decodeURIComponent, encodeURI: () => encodeURI, decodeURI: () => decodeURI, console: () => console, setTimeout: () => setTimeout, clearTimeout: () => clearTimeout,
  Uint8Array: () => Uint8Array, Buffer: () => Buffer, process: () => process, BigInt: () => BigInt, Reflect: () => Reflect, Function: () => $$ev_function,
});

function $$ev_read(text, params) {
  const parts = $$ev_parts(text);
  let at = 0, now = parts[0];
  const next = () => { const p = now; now = parts[++at]; return p; };
  const wrong = (p = now) => new SyntaxError(p.t === "end" ? "Unexpected end of input" : p.t === "name" ? ($$ev_WORDS.includes(" " + p.v + " ") ? "Unexpected token '" + p.v + "'" : "Unexpected identifier '" + p.v + "'") : p.t === "number" || p.t === "bigint" ? "Unexpected number" : p.t === "string" ? "Unexpected string" : p.t === "template" ? "Unexpected template string" : "Unexpected token '" + p.v + "'");
  const is = (v) => now.t === "p" && now.v === v;
  const word = (v) => now.t === "name" && now.v === v && !now.escaped;
  const ahead = (k, v) => parts[at + k] !== undefined && parts[at + k].t === "p" && parts[at + k].v === v;
  const take = (v) => { if (is(v)) { next(); return true; } return false; };
  const need = (v) => { if (!take(v)) throw wrong(); };
  const ends = () => { if (take(";") || is("}") || now.t === "end" || now.nl) return; throw wrong(); };
  let scope = null;

  const name = () => {
    if (now.t !== "name" || $$ev_WORDS.includes(" " + now.v + " ")) throw wrong();
    return next().v;
  };
  // The run-time scope that holds a name is known when the function has been
  // read to its end, so a name is looked up when it is first used.
  const find = (from, n) => {
    let up = 0;
    for (let s = from; s !== null; s = s.up) {
      const i = s.names.get(n);
      if (i !== undefined) return { up, i, kind: s.kinds[i] };
      up++;
    }
    return null;
  };
  const load = (n, asked) => {
    const from = scope;
    if (n === "arguments") for (let s = scope; s !== null; s = s.up) if (s.f !== null && !s.f.arrow) { s.f.args = true; if (!s.f.scope.names.has(n)) s.f.scope.add(n, "var"); break; }
    let run = null;
    const first = (env) => {
      const w = find(from, n);
      if (w === null) run = () => $$ev_global(n, asked);
      else {
        const { up, i } = w;
        const checked = (v) => { if (v === $$ev_LATER) throw new ReferenceError("Cannot access '" + n + "' before initialization"); return v; };
        run = up === 0 ? (e) => checked(e[i]) : up === 1 ? (e) => checked(e[0][i]) : up === 2 ? (e) => checked(e[0][0][i]) : (e) => { for (let k = up; k > 0; k--) e = e[0]; return checked(e[i]); };
      }
      return run(env);
    };
    return (env) => (run === null ? first(env) : run(env));
  };
  const store = (n, declares) => {
    const from = scope;
    let w, known = false;
    return (env, v) => {
      if (!known) { w = find(from, n); known = true; }
      if (w === null) { globalThis[n] = v; return; }
      let e = env;
      for (let k = w.up; k > 0; k--) e = e[0];
      if (!declares) {
        if (e[w.i] === $$ev_LATER) throw new ReferenceError("Cannot access '" + n + "' before initialization");
        if (w.kind === "const") throw new TypeError("Assignment to constant variable.");
        if (w.kind === "self") return;
      }
      e[w.i] = v;
    };
  };

  // Names that a pattern declares, and how it takes a value.
  const pattern = (kind) => {
    const target = () => {
      if (is("[") || is("{")) return pattern(kind);
      if (kind === null) {
        const e = postfix();
        if (e.put === undefined) throw new SyntaxError("Invalid destructuring assignment target");
        return e.put;
      }
      const n = name();
      declare(n, kind);
      return store(n, true);
    };
    const withDefault = () => {
      const from = at, put = target();
      if (!take("=")) return put;
      const d = named(assignment(), parts[from].v);
      return (env, v) => put(env, v === undefined ? d(env) : v);
    };
    if (take("[")) {
      const puts = [];
      let rest = null;
      while (!take("]")) {
        if (take(",")) { puts.push(null); continue; }
        if (take("...")) { rest = target(); need("]"); break; }
        puts.push(withDefault());
        if (!is("]")) need(",");
      }
      return (env, v) => {
        if (v === undefined || v === null) throw new TypeError(v + " is not iterable");
        const all = Array.isArray(v) ? v : [...v];
        for (let i = 0; i < puts.length; i++) if (puts[i] !== null) puts[i](env, all[i]);
        if (rest !== null) rest(env, all.slice(puts.length));
      };
    }
    need("{");
    const keys = [], puts = [];
    let rest = null;
    while (!take("}")) {
      if (take("...")) { rest = target(); need("}"); break; }
      if (now.t === "name" && !ahead(1, ":")) {
        const n = now.v;
        keys.push(() => n);
        puts.push(withDefault());
      } else {
        keys.push(key());
        need(":");
        puts.push(withDefault());
      }
      if (!is("}")) need(",");
    }
    return (env, v) => {
      if (v === undefined || v === null) throw new TypeError("Cannot destructure '" + v + "' as it is " + v + ".");
      const taken = [];
      for (let i = 0; i < puts.length; i++) { const k = keys[i](env); taken.push(typeof k === "symbol" ? k : String(k)); puts[i](env, v[k]); }
      if (rest !== null) { const o = {}; for (const k of Object.keys(v)) if (!taken.includes(k)) o[k] = v[k]; rest(env, o); }
    };
  };
  const declare = (n, kind) => {
    if (kind === "var") {
      // Up to the function.
      for (let s = scope; ; s = s.up) {
        if (s.f !== null) { s.add(n, "var"); return; }
        const i = s.names.get(n);
        if (i !== undefined && s.kinds[i] !== "catch" && s.kinds[i] !== "function") throw new SyntaxError("Identifier '" + n + "' has already been declared");
      }
    }
    scope.add(n, kind);
  };

  // A function that has no name gets that of what it is given to.
  const named = (e, n) => { if (e.fn !== undefined && e.fn.name === "") e.fn.name = n; return e; };

  const key = () => {
    if (take("[")) { const e = assignment(); need("]"); return e; }
    const p = next();
    if (p.t === "name" || p.t === "string") return () => p.v;
    if (p.t === "number") { const v = String(p.v); return () => v; }
    if (p.t === "bigint") return () => p.v;
    throw wrong(p);
  };

  // `read()` reads the parameters, and the body starts at "{" or is an
  // expression.
  const func = (fname, arrow, read, from, self = false) => {
    const outer = scope, f = { arrow, name: fname, args: false, scope: null, length: 0, strict: outer !== null && $$ev_strict(outer) };
    if (self) { scope = new $$ev_Scope(scope, null); scope.add(fname, "self"); }
    const made = scope;
    f.scope = scope = new $$ev_Scope(scope, f);
    if (!arrow) scope.add("this", "var");
    const inner = scope, puts = read(f);
    let body, value = null;
    if (arrow && !is("{")) value = assignment();
    else {
      need("{");
      if (now.t === "string" && now.raw === "use strict" && (parts[at + 1].v === ";" || parts[at + 1].v === "}" || parts[at + 1].nl)) f.strict = true;
      body = statements("}");
      need("}");
    }
    scope = outer;
    const end = parts[at - 1];
    f.text = text.slice(from, end.at + end.v.length);
    const call = (up, t, a) => {
      const env = inner.make(up);
      if (!arrow) {
        env[1] = f.strict || t !== undefined && t !== null ? t : globalThis;
        if (f.args) env[inner.names.get("arguments")] = a;
      }
      for (let i = 0; i < puts.length; i++) puts[i](env, a, i);
      if (value !== null) return value(env);
      if (body(env) !== 3) return undefined;
      const v = $$ev_value;
      $$ev_value = undefined;
      return v;
    };
    const e = (env) => {
      const up = self ? made.make(env) : env;
      const g = arrow ? (...a) => call(up, undefined, a) : function (...a) { return call(up, this, a); };
      if (self) up[1] = g;
      return $$ev_titled(g, f);
    };
    e.fn = f;
    return e;
  };
  const parameters = (f) => {
    const puts = [];
    let counting = true;
    need("(");
    while (!take(")")) {
      if (take("...")) {
        const put = is("[") || is("{") ? pattern("param") : (declare(now.v, "param"), store(name(), true));
        puts.push((env, a, i) => put(env, a.slice(i)));
        need(")");
        break;
      }
      const n = now.v, put = is("[") || is("{") ? pattern("param") : (declare(name(), "param"), store(n, true));
      if (take("=")) {
        const d = named(assignment(), n);
        counting = false;
        puts.push((env, a, i) => put(env, a[i] === undefined ? d(env) : a[i]));
      } else {
        if (counting) f.length++;
        puts.push((env, a, i) => put(env, a[i]));
      }
      if (!is(")")) need(",");
    }
    return puts;
  };
  const one = (f) => {
    const n = name();
    declare(n, "param");
    f.length = 1;
    const put = store(n, true);
    return [(env, a) => put(env, a[0])];
  };
  // Whether "(" at the present place begins the parameters of an arrow function.
  const arrows = () => {
    let depth = 0;
    for (let k = at; k < parts.length; k++) {
      const p = parts[k];
      if (p.t !== "p") continue;
      if (p.v === "(" || p.v === "[" || p.v === "{") depth++;
      else if ((p.v === ")" || p.v === "]" || p.v === "}") && --depth === 0) return parts[k + 1].t === "p" && parts[k + 1].v === "=>" && !parts[k + 1].nl;
    }
    return false;
  };

  const spread = (close) => {
    const all = [], many = [];
    let any = false;
    while (!take(close)) {
      if (is(",") && close === "]") { next(); all.push(null); many.push(false); continue; }
      const s = take("...");
      any = any || s;
      many.push(s);
      all.push(assignment());
      if (!is(close)) need(",");
    }
    if (!any && !all.includes(null)) {
      if (all.length === 0) return () => [];
      if (all.length === 1) { const a = all[0]; return (env) => [a(env)]; }
      if (all.length === 2) { const a = all[0], b = all[1]; return (env) => [a(env), b(env)]; }
      return (env) => { const out = []; for (let i = 0; i < all.length; i++) out.push(all[i](env)); return out; };
    }
    return (env) => {
      const out = [];
      for (let i = 0; i < all.length; i++) {
        if (all[i] === null) out.length++;
        else if (many[i]) for (const x of all[i](env)) out.push(x);
        else out.push(all[i](env));
      }
      return out;
    };
  };

  const object = () => {
    const puts = [];
    while (!take("}")) {
      if (take("...")) { const e = assignment(); puts.push((o, env) => { Object.assign(o, e(env)); }); } else {
        const from = now.at, p = now, plain = () => ahead(1, ",") || ahead(1, "}") || ahead(1, ":") || ahead(1, "(") || ahead(1, "=");
        if ((word("get") || word("set")) && !plain()) {
          const get = next().v === "get", k = key(), f = func("", false, parameters, from);
          puts.push((o, env) => { const d = { configurable: true, enumerable: true }; d[get ? "get" : "set"] = f(env); Object.defineProperty(o, k(env), d); });
        } else {
          if ((word("async") && !plain()) || is("*")) throw $$ev_not(is("*") ? "function*" : "async");
          if (now.t === "name" && (ahead(1, ",") || ahead(1, "}") || ahead(1, "="))) {
            const n = name(), e = load(n);
            if (is("=")) throw new SyntaxError("Invalid shorthand property initializer");
            puts.push((o, env) => { o[n] = e(env); });
          } else {
            const computed = is("["), k = key();
            let e;
            if (is("(")) e = func("", false, parameters, from);
            else { need(":"); e = assignment(); }
            if (!computed) {
              const n = String(p.v);
              named(e, n);
              if (n === "__proto__" && p.t !== "p") puts.push((o, env) => { const v = e(env); if (v === null || typeof v === "object") Object.setPrototypeOf(o, v); });
              else puts.push((o, env) => { o[n] = e(env); });
            } else puts.push((o, env) => { const n = k(env); o[n] = e(env); });
          }
        }
      }
      if (!is("}")) need(",");
    }
    return (env) => { const o = {}; for (let i = 0; i < puts.length; i++) puts[i](o, env); return o; };
  };

  const template = (first, tag) => {
    const texts = [first.last === undefined ? "" : first.v], raws = [first.raw], all = [];
    let p = first;
    while (!p.last) {
      all.push(expression());
      if (now.t !== "template") throw wrong();
      p = next();
      texts.push(p.v);
      raws.push(p.raw);
    }
    if (tag) { texts.raw = raws; return { texts, all }; }
    return (env) => { let s = texts[0]; for (let i = 0; i < all.length; i++) s += `${all[i](env)}` + texts[i + 1]; return s; };
  };

  const primary = () => {
    const p = now;
    if (p.t === "number" || p.t === "string") { next(); const v = p.v; return () => v; }
    if (p.t === "bigint") { next(); const v = BigInt(p.v); return () => v; }
    if (p.t === "regexp") { next(); return () => new RegExp(p.v, p.flags); }
    if (p.t === "template" && p.start) { next(); return template(p, false); }
    if (p.t === "p") {
      if (p.v === "(") {
        if (arrows()) return func("", true, arrowed, p.at);
        next();
        const e = expression();
        need(")");
        // `(a) = 1` is allowed, `(function () {})` stays one, and `(a?.b).c` is no chain.
        const out = (env) => e(env);
        if (e.put !== undefined) { out.put = e.put; out.ref = e.ref; out.id = e.id; out.drop = e.drop; }
        return out;
      }
      if (p.v === "[") { next(); return spread("]"); }
      if (p.v === "{") { next(); return object(); }
      throw wrong();
    }
    if (p.t !== "name") throw wrong();
    if (!p.escaped) {
      if (p.v === "function") {
        next();
        if (is("*")) throw $$ev_not("function*");
        const n = is("(") ? "" : name();
        return func(n, false, parameters, p.at, n !== "");
      }
      if (p.v === "this") { next(); return load("this"); }
      if (p.v === "null") { next(); return () => null; }
      if (p.v === "true") { next(); return () => true; }
      if (p.v === "false") { next(); return () => false; }
      if (p.v === "class") throw $$ev_not("class");
      if (p.v === "import") throw $$ev_not("import");
      if (p.v === "async" && !parts[at + 1].nl && (parts[at + 1].t === "name" && !$$ev_WORDS.includes(" " + parts[at + 1].v + " ") || parts[at + 1].v === "function" && parts[at + 1].t === "name")) throw $$ev_not("async");
      if (p.v === "async" && ahead(1, "(")) { next(); const a = arrows(); at--; now = p; if (a) throw $$ev_not("async"); }
      if (ahead(1, "=>") && !parts[at + 1].nl) return func("", true, arrowed, p.at);
    }
    const n = name(), e = load(n);
    e.put = store(n, false);
    for (let s = scope; s !== null; s = s.up) if (s.open) return inWith(n, e);
    e.id = n;
    e.asked = load(n, true);
    return e;
  };
  // A name in the body of `with`, which can be a property of its object.
  const inWith = (n, plain) => {
    const from = scope, typed = load(n, true), put = plain.put;
    const holder = (env) => {
      let at = env;
      for (let s = from; s !== null && !s.names.has(n); s = s.up) { if (s.open && at[1] !== $$ev_LATER && n in at[1]) return at[1]; at = at[0]; }
      return null;
    };
    const e = (env) => { const o = holder(env); return o === null ? plain(env) : $$ev_get(o, n); };
    e.put = (env, v) => { const o = holder(env); if (o === null) put(env, v); else o[n] = v; };
    e.asked = (env) => { const o = holder(env); return o === null ? typed(env) : $$ev_get(o, n); };
    e.id = n;
    e.holder = holder;
    return e;
  };
  const arrowed = (f) => { const puts = is("(") ? parameters(f) : one(f); need("=>"); return puts; };

  const shown = (from) => text.slice(from, parts[at - 1].at + String(parts[at - 1].v).length);
  const member = (obj, k, fixed) => {
    const get = fixed !== null ? (env) => {
      const o = obj(env);
      if (o === undefined || o === null) throw new TypeError("Cannot read properties of " + o + " (reading '" + fixed + "')");
      return $$ev_get(o, fixed);
    } : (env) => {
      const o = obj(env), i = k(env);
      if (o === undefined || o === null) throw new TypeError("Cannot read properties of " + o + " (reading '" + String(i) + "')");
      return $$ev_get(o, i);
    };
    // The object and the key, once.
    get.ref = fixed !== null ? (env) => [obj(env), fixed] : (env) => [obj(env), k(env)];
    get.put = (env, v) => { const [o, i] = get.ref(env); $$ev_set(o, i, v); };
    get.drop = true;
    return get;
  };
  const SHORT = { short: true };
  // `a.b(c)[d]` after what was read.
  const chain = (first, from, calls) => {
    let e = first, short = false;
    for (;;) {
      if (take(".") ) {
        if (is("#")) throw $$ev_not("#" + parts[at + 1].v);
        if (now.t !== "name") throw wrong();
        e = member(e, null, next().v);
      } else if (is("?.")) {
        if (!calls) throw new SyntaxError("Invalid optional chain from new expression");
        next();
        short = true;
        const inner = e, held = e.ref;
        if (is("(")) {
          next();
          const a = spread(")");
          if (held !== undefined) e = (env) => { const [o, k] = held(env); if (o === SHORT) return SHORT; const f = $$ev_get(o, k); if (f === undefined || f === null) return SHORT; return $$ev_call(o, k, a(env), "(intermediate value)"); };
          else e = (env) => { const f = inner(env); if (f === SHORT || f === undefined || f === null) return SHORT; return f.apply(undefined, a(env)); };
        } else {
          let k = null, fixed = null;
          if (take("[")) { k = expression(); need("]"); } else if (now.t === "name") fixed = next().v;
          else throw wrong();
          const obj = (env) => { const o = inner(env); return o === undefined || o === null ? SHORT : o; };
          e = (env) => { const o = obj(env); return o === SHORT ? SHORT : $$ev_get(o, fixed !== null ? fixed : k(env)); };
          e.ref = (env) => { const o = obj(env); return [o, o === SHORT ? "" : fixed !== null ? fixed : k(env)]; };
        }
        // What follows is not done either.
        const before = e;
        e = chained(before);
      } else if (take("[")) {
        const k = expression();
        need("]");
        e = member(e, k, null);
      } else if (calls && take("(")) {
        const what = shown(from).slice(0, -1).trimEnd(), a = spread(")");
        e = call(e, a, what);
      } else if (now.t === "template" && now.start) {
        const { texts, all } = template(next(), true), f = e;
        e = f.ref !== undefined ? (env) => { const [o, k] = f.ref(env); return $$ev_call(o, k, [texts, ...all.map((x) => x(env))], "(intermediate value)"); } : (env) => f(env)(texts, ...all.map((x) => x(env)));
      } else break;
      if (short && e.short === undefined) e = chained(e);
    }
    if (!short) return e;
    const whole = e, out = (env) => { try { const v = whole(env); return v === SHORT ? undefined : v; } catch (x) { if (x === SHORT) return undefined; throw x; } };
    if (whole.ref !== undefined) { out.ref = (env) => { try { const r = whole.ref(env); return r[0] === SHORT ? [{}, ""] : r; } catch (x) { if (x === SHORT) return [{}, ""]; throw x; } }; out.drop = true; }
    return out;
  };
  // A step of a chain that stops the whole chain when it is given nothing.
  const chained = (e) => {
    const out = (env) => { const v = e(env); if (v === SHORT) throw SHORT; return v; };
    if (e.ref !== undefined) out.ref = (env) => { const r = e.ref(env); if (r[0] === SHORT) throw SHORT; return r; };
    out.short = true;
    return out;
  };
  const call = (f, a, what) => {
    if (f.ref !== undefined) {
      const ref = f.ref;
      return (env) => {
        const r = ref(env);
        if (r[0] === undefined || r[0] === null) return $$ev_call(r[0], r[1], [], what);
        return $$ev_call(r[0], r[1], a(env), what);
      };
    }
    return (env) => {
      const held = f.holder === undefined ? null : f.holder(env);
      if (held !== null) return $$ev_call(held, f.id, a(env), what);
      const g = f(env);
      if (typeof g !== "function") throw new TypeError(what + " is not a function");
      const all = a(env);
      switch (all.length) {
        case 0: return g();
        case 1: return g(all[0]);
        case 2: return g(all[0], all[1]);
        default: return g(...all);
      }
    };
  };
  const made = () => {
    next();
    if (is(".")) throw $$ev_not("new.target");
    const from = now.at, f = chain(word("new") ? made() : primary(), from, false), what = shown(from), a = take("(") ? spread(")") : () => [];
    return (env) => { const g = f(env), all = a(env); if (typeof g !== "function") throw new TypeError(what + " is not a constructor"); return new g(...all); };
  };
  const postfix = () => {
    const from = now.at, e = word("new") ? chain(made(), from, true) : chain(primary(), from, true);
    if ((is("++") || is("--")) && !now.nl) {
      if (e.put === undefined) throw new SyntaxError("Invalid left-hand side expression in postfix operation");
      return step(e, next().v === "++" ? 1 : -1, true);
    }
    return e;
  };
  const step = (e, by, after) => {
    const add = (v) => (typeof v === "bigint" ? v + BigInt(by) : v + by);
    if (e.ref !== undefined) return (env) => { const [o, k] = e.ref(env), old = $$ev_number(o[k]), v = add(old); $$ev_set(o, k, v); return after ? old : v; };
    return (env) => { const old = $$ev_number(e(env)), v = add(old); e.put(env, v); return after ? old : v; };
  };
  const unary = () => {
    const p = now;
    if (p.t === "p") {
      if (p.v === "!") { next(); const e = unary(); return (env) => !e(env); }
      if (p.v === "-") { next(); const e = unary(); powered(); return (env) => -e(env); }
      if (p.v === "+") { next(); const e = unary(); powered(); return (env) => +e(env); }
      if (p.v === "~") { next(); const e = unary(); powered(); return (env) => ~e(env); }
      if (p.v === "++" || p.v === "--") {
        next();
        const e = unary();
        if (e.put === undefined) throw new SyntaxError("Invalid left-hand side expression in prefix operation");
        return step(e, p.v === "++" ? 1 : -1, false);
      }
    } else if (p.t === "name" && !p.escaped) {
      if (p.v === "typeof") { next(); const e = unary(); powered(); const g = e.asked !== undefined ? e.asked : e; return (env) => typeof g(env); }
      if (p.v === "void") { next(); const e = unary(); powered(); return (env) => { e(env); return undefined; }; }
      if (p.v === "delete") {
        next();
        const e = unary();
        powered();
        if (e.ref !== undefined) return (env) => { const [o, k] = e.ref(env); return delete o[k]; };
        return e.id !== undefined ? () => false : (env) => { e(env); return true; };
      }
    }
    return postfix();
  };
  const powered = () => { if (is("**")) throw new SyntaxError("Unary operator used immediately before exponentiation expression. Parenthesis must be used to disambiguate operator precedence"); };
  let withoutIn = false;
  const level = () => {
    if (now.t !== "p" && !(now.t === "name" && !now.escaped && (now.v === "instanceof" || now.v === "in" && !withoutIn))) return 0;
    const l = $$ev_LEVELS[now.v];
    return l === undefined ? 0 : l;
  };
  const binary = (low) => {
    let left = unary();
    for (;;) {
      const l = level();
      if (l === 0 || l < low) return left;
      const op = next().v, right = binary(op === "**" ? l : l + 1);
      left = $$ev_binary(op, left, right);
    }
  };
  const inside = (read) => { const was = withoutIn; withoutIn = false; try { return read(); } finally { withoutIn = was; } };
  // Whether a pattern that is assigned to starts here.
  const assigns = () => {
    let depth = 0;
    for (let k = at; k < parts.length; k++) {
      const p = parts[k];
      if (p.t !== "p") continue;
      if (p.v === "(" || p.v === "[" || p.v === "{") depth++;
      else if ((p.v === ")" || p.v === "]" || p.v === "}") && --depth === 0) { const q = parts[k + 1]; return q.t === "p" && q.v === "=" || !withoutIn ? q.t === "p" && q.v === "=" : q.t === "name" && (q.v === "of" || q.v === "in"); }
    }
    return false;
  };
  const assignment = () => {
    if ((is("[") || is("{")) && assigns()) {
      const put = inside(() => pattern(null));
      need("=");
      const e = assignment();
      return (env) => { const v = e(env); put(env, v); return v; };
    }
    const left = binary(1);
    if (now.t !== "p") return left;
    if (take("?")) {
      const a = inside(assignment);
      need(":");
      const b = assignment();
      return (env) => (left(env) ? a(env) : b(env));
    }
    const op = now.v;
    if (op !== "=" && !(op.length > 1 && op.endsWith("=") && $$ev_LEVELS[op] === undefined)) return left;
    if (left.put === undefined) throw new SyntaxError("Invalid left-hand side in assignment");
    next();
    const right = named(assignment(), left.id !== undefined ? left.id : "");
    const ref = left.ref;
    if (op === "=") {
      if (ref !== undefined) return (env) => { const r = ref(env), v = right(env); $$ev_set(r[0], r[1], v); return v; };
      return (env) => { const v = right(env); left.put(env, v); return v; };
    }
    const o = op.slice(0, -1);
    if (o === "&&" || o === "||" || o === "??") {
      const stops = o === "&&" ? (v) => !v : o === "||" ? (v) => !!v : (v) => v !== undefined && v !== null;
      if (ref !== undefined) return (env) => { const [x, k] = ref(env), old = x[k]; if (stops(old)) return old; const v = right(env); $$ev_set(x, k, v); return v; };
      return (env) => { const old = left(env); if (stops(old)) return old; const v = right(env); left.put(env, v); return v; };
    }
    const both = $$ev_binary(o, (p) => p[0], (p) => p[1](p[2]));
    if (ref !== undefined) return (env) => { const [x, k] = ref(env), v = both([x[k], right, env]); $$ev_set(x, k, v); return v; };
    return (env) => { const v = both([left(env), right, env]); left.put(env, v); return v; };
  };
  const expression = () => {
    let e = assignment();
    while (take(",")) { const a = e, b = assignment(); e = (env) => { a(env); return b(env); }; }
    return e;
  };

  // --- statements -----------------------------------------------------------
  const labels = [];
  const statements = (close) => {
    const all = [], early = [];
    while (!(close === "" ? now.t === "end" : is(close))) {
      if (now.t === "end") throw wrong();
      if (close === "case" && (word("case") || word("default") || is("}"))) break;
      const s = statement(true);
      if (s === null) continue;
      if (s.early) early.push(s); else all.push(s);
    }
    const list = [...early, ...all];
    if (list.length === 1) return list[0];
    return (env) => { for (let i = 0; i < list.length; i++) { const how = list[i](env); if (how !== 0) return how; } return 0; };
  };
  const scoped = (read) => {
    const outer = scope, s = new $$ev_Scope(scope, null);
    scope = s;
    try {
      const run = read(s);
      return { run, s, own: () => s.kinds.length > 1 };
    } finally { scope = outer; }
  };
  const block = () => {
    need("{");
    const { run, s } = scoped(() => { const b = statements("}"); need("}"); return b; });
    return (env) => run(s.make(env));
  };
  const declared = (kind) => {
    const all = [];
    do {
      const n = now.v, whole = is("[") || is("{"), put = whole ? pattern(kind) : (declare(name(), kind), store(n, true));
      if (take("=")) { const e = named(assignment(), n); all.push((env) => put(env, e(env))); } else if (word("of") || word("in")) { all.each = put; return all; } else {
        if (whole) throw new SyntaxError("Missing initializer in destructuring declaration");
        if (kind === "const") throw new SyntaxError("Missing initializer in const declaration");
        if (kind === "let") all.push((env) => put(env, undefined));
      }
    } while (take(","));
    return all;
  };
  const declares = () => word("var") || word("const") || word("let") && (parts[at + 1].t === "name" && parts[at + 1].v !== "in" && parts[at + 1].v !== "instanceof" || ahead(1, "[") || ahead(1, "{"));
  const mine = (own) => $$ev_label === null || own.includes($$ev_label);
  // Runs the body of a loop: whether the loop ends, with `loop.how`.
  const turn = (body, env, own) => {
    const how = body(env);
    if (how === 0) return -1;
    if (how === 2 && mine(own)) { $$ev_label = null; return -1; }
    if (how === 1 && $$ev_label === null) return 0;
    return how;
  };
  const loop = () => { const own = labels.splice(0); return own; };
  const body = () => { const s = statement(false); return s === null ? () => 0 : s; };
  const forLoop = () => {
    const own = loop();
    next();
    if (word("await")) throw $$ev_not("for await");
    need("(");
    let kind = null, first = null, each = null;
    const { run, s } = scoped((mineScope) => {
      if (!is(";")) {
        withoutIn = true;
        if (declares()) {
          kind = next().v;
          const all = declared(kind);
          if (all.each !== undefined) each = all.each;
          else first = (env) => { for (const d of all) d(env); };
        } else if ((is("[") || is("{")) && assigns()) each = pattern(null);
        else {
          const e = expression();
          if (word("of") || word("in")) { if (e.put === undefined) throw new SyntaxError("Invalid left-hand side in for-loop"); each = e.put; } else first = e;
        }
        withoutIn = false;
      }
      if (each !== null) {
        const of = next().v === "of", e = of ? assignment() : expression();
        need(")");
        const b = body();
        return (outer) => {
          const from = e(mineScope.make(outer));
          if (of) {
            if (from === undefined || from === null || typeof from !== "string" && typeof from[Symbol.iterator] !== "function") throw new TypeError(from + " is not iterable");
            for (const v of from) { const env = mineScope.make(outer); each(env, v); const how = turn(b, env, own); if (how >= 0) return how; }
          } else {
            for (const k in from) { const env = mineScope.make(outer); each(env, k); const how = turn(b, env, own); if (how >= 0) return how; }
          }
          return 0;
        };
      }
      need(";");
      const test = is(";") ? null : expression();
      need(";");
      const step = is(")") ? null : expression();
      need(")");
      const b = body();
      return (outer) => {
        let env = mineScope.make(outer);
        if (first !== null) first(env);
        for (;;) {
          if (test !== null && !test(env)) return 0;
          const how = turn(b, env, own);
          if (how >= 0) return how;
          // Each turn has its own variables.
          if (kind === "let") env = env.slice();
          if (step !== null) step(env);
        }
      };
    });
    return run;
  };
  const fn = (whole) => {
    const from = next().at;
    if (is("*")) throw $$ev_not("function*");
    const n = name(), kind = scope.f !== null ? "function" : "function";
    scope.add(n, kind);
    // Also a variable of the function, as programs that are not strict have it.
    let outer = null;
    if (scope.f === null) {
      let s = scope.up, free = true;
      for (; s.f === null; s = s.up) if (s.names.has(n)) free = false;
      if (free && !(s.names.has(n) && (s.kinds[s.names.get(n)] === "let" || s.kinds[s.names.get(n)] === "const"))) { s.add(n, "var"); const here = scope; scope = scope.up; outer = store(n, true); scope = here; }
    }
    const put = store(n, true), e = func(n, false, parameters, from);
    const run = (env) => { const g = e(env); put(env, g); if (outer !== null) outer(env[0], g); return 0; };
    run.early = true;
    return run;
  };
  const statement = (whole) => {
    if (now.t === "p") {
      if (is("{")) { labels.length = 0; return block(); }
      if (take(";")) return null;
    }
    if (now.t === "name" && !now.escaped) {
      const w = now.v;
      if (ahead(1, ":") && !$$ev_WORDS.includes(" " + w + " ")) {
        next();
        next();
        labels.push(w);
        const s = statement(false);
        labels.length = 0;
        if (s === null) return null;
        return (env) => { const how = s(env); if (how === 1 && $$ev_label === w) { $$ev_label = null; return 0; } return how; };
      }
      if (!(w === "for" || w === "while" || w === "do")) labels.length = 0;
      if (declares()) {
        const kind = next().v;
        if (!whole && kind !== "var") throw new SyntaxError("Lexical declaration cannot appear in a single-statement context");
        const all = declared(kind);
        if (all.each !== undefined) throw wrong();
        ends();
        if (all.length === 1) { const d = all[0]; return (env) => { d(env); return 0; }; }
        return (env) => { for (let i = 0; i < all.length; i++) all[i](env); return 0; };
      }
      switch (w) {
        case "function": return fn(whole);
        case "class": throw $$ev_not("class");
        case "import": case "export": throw new SyntaxError(w === "import" ? "Cannot use import statement outside a module" : "Unexpected token 'export'");
        case "with": {
          if ($$ev_strict(scope)) throw new SyntaxError("Strict mode code may not include a with statement");
          next();
          need("(");
          const of = expression();
          need(")");
          const { run, s } = scoped((own) => { own.open = true; own.kinds.push("with"); return body(); });
          return (outer) => {
            const o = of(outer);
            if (o === undefined || o === null) throw new TypeError("Cannot convert undefined or null to object");
            const env = s.make(outer);
            env[1] = o;
            return run(env);
          };
        }
        case "debugger": next(); ends(); return null;
        case "async": if (parts[at + 1].t === "name" && parts[at + 1].v === "function" && !parts[at + 1].nl) throw $$ev_not("async"); break;
        case "if": {
          next();
          need("(");
          const test = expression();
          need(")");
          const a = body();
          if (!word("else")) return (env) => (test(env) ? a(env) : 0);
          next();
          const b = body();
          return (env) => (test(env) ? a(env) : b(env));
        }
        case "for": return forLoop();
        case "while": {
          const own = loop();
          next();
          need("(");
          const test = expression();
          need(")");
          const b = body();
          return (env) => { while (test(env)) { const how = turn(b, env, own); if (how >= 0) return how; } return 0; };
        }
        case "do": {
          const own = loop();
          next();
          const b = body();
          if (!word("while")) throw wrong();
          next();
          need("(");
          const test = expression();
          need(")");
          take(";");
          return (env) => { do { const how = turn(b, env, own); if (how >= 0) return how; } while (test(env)); return 0; };
        }
        case "return": {
          next();
          if (is(";") || is("}") || now.t === "end" || now.nl) { ends(); return () => { $$ev_value = undefined; return 3; }; }
          const e = expression();
          ends();
          return (env) => { $$ev_value = e(env); return 3; };
        }
        case "break": case "continue": {
          next();
          const l = now.t === "name" && !now.nl && !is("}") ? name() : null, how = w === "break" ? 1 : 2;
          ends();
          return () => { $$ev_label = l; return how; };
        }
        case "throw": {
          next();
          if (now.nl) throw new SyntaxError("Illegal newline after throw");
          const e = expression();
          ends();
          return (env) => { throw e(env); };
        }
        case "switch": {
          next();
          need("(");
          const of = expression();
          need(")");
          need("{");
          const tests = [], runs = [];
          let other = -1;
          const { s } = scoped(() => {
            while (!take("}")) {
              if (word("default")) { if (other >= 0) throw new SyntaxError("More than one default clause in switch statement"); next(); other = tests.length; tests.push(null); } else if (word("case")) { next(); tests.push(expression()); } else throw wrong();
              need(":");
              runs.push(statements("case"));
            }
          });
          return (outer) => {
            const v = of(outer), env = s.make(outer);
            let i = 0;
            while (i < tests.length && !(tests[i] !== null && tests[i](env) === v)) i++;
            if (i === tests.length) i = other;
            if (i < 0) return 0;
            for (; i < runs.length; i++) { const how = runs[i](env); if (how === 1 && $$ev_label === null) return 0; if (how !== 0) return how; }
            return 0;
          };
        }
        case "try": {
          next();
          const b = block();
          let c = null, last = null;
          if (word("catch")) {
            next();
            c = scoped((own) => {
              let put = null;
              if (take("(")) { put = is("[") || is("{") ? pattern("let") : (declare(now.v, "catch"), store(name(), true)); need(")"); }
              const run = block();
              return (env, x) => { if (put !== null) put(env, x); return run(env); };
            });
          }
          if (word("finally")) { next(); last = block(); }
          if (c === null && last === null) throw new SyntaxError("Missing catch or finally after try");
          const main = c === null ? b : (env) => { try { return b(env); } catch (x) { return c.run(c.s.make(env), x); } };
          if (last === null) return main;
          return (env) => {
            let how = 0, v, l = null, failed = false, x;
            try { how = main(env); v = $$ev_value; l = $$ev_label; } catch (y) { failed = true; x = y; }
            const then = last(env);
            if (then !== 0) return then;
            if (failed) throw x;
            $$ev_value = v;
            $$ev_label = l;
            return how;
          };
        }
      }
    }
    const e = expression();
    ends();
    return (env) => { e(env); return 0; };
  };

  // --- the whole --------------------------------------------------------------
  // The text is `(function anonymous(a, b\n) {\n...\n})`.
  need("(");
  const from = next().at;
  next();
  const e = func("anonymous", false, parameters, from);
  need(")");
  if (now.t !== "end") throw wrong();
  return e;
}
// The methods of the language, whose names are only known as the text is read:
// a compiled program has those that it names. `$$ev_KINDS` says which values
// have them.
const $$ev_METHODS = {
  add: (o, a) => o.add(...a),
  at: (o, a) => o.at(...a),
  catch: (o, a) => o.catch(...a),
  charAt: (o, a) => o.charAt(...a),
  charCodeAt: (o, a) => o.charCodeAt(...a),
  clear: (o, a) => o.clear(...a),
  codePointAt: (o, a) => o.codePointAt(...a),
  concat: (o, a) => o.concat(...a),
  copyWithin: (o, a) => o.copyWithin(...a),
  delete: (o, a) => o.delete(...a),
  endsWith: (o, a) => o.endsWith(...a),
  entries: (o, a) => o.entries(...a),
  every: (o, a) => o.every(...a),
  exec: (o, a) => o.exec(...a),
  fill: (o, a) => o.fill(...a),
  filter: (o, a) => o.filter(...a),
  finally: (o, a) => o.finally(...a),
  find: (o, a) => o.find(...a),
  findIndex: (o, a) => o.findIndex(...a),
  findLast: (o, a) => o.findLast(...a),
  findLastIndex: (o, a) => o.findLastIndex(...a),
  flat: (o, a) => o.flat(...a),
  flatMap: (o, a) => o.flatMap(...a),
  forEach: (o, a) => o.forEach(...a),
  get: (o, a) => o.get(...a),
  getDate: (o, a) => o.getDate(...a),
  getDay: (o, a) => o.getDay(...a),
  getFullYear: (o, a) => o.getFullYear(...a),
  getHours: (o, a) => o.getHours(...a),
  getMilliseconds: (o, a) => o.getMilliseconds(...a),
  getMinutes: (o, a) => o.getMinutes(...a),
  getMonth: (o, a) => o.getMonth(...a),
  getSeconds: (o, a) => o.getSeconds(...a),
  getTime: (o, a) => o.getTime(...a),
  getTimezoneOffset: (o, a) => o.getTimezoneOffset(...a),
  getUTCDate: (o, a) => o.getUTCDate(...a),
  getUTCDay: (o, a) => o.getUTCDay(...a),
  getUTCFullYear: (o, a) => o.getUTCFullYear(...a),
  getUTCHours: (o, a) => o.getUTCHours(...a),
  getUTCMilliseconds: (o, a) => o.getUTCMilliseconds(...a),
  getUTCMinutes: (o, a) => o.getUTCMinutes(...a),
  getUTCMonth: (o, a) => o.getUTCMonth(...a),
  getUTCSeconds: (o, a) => o.getUTCSeconds(...a),
  has: (o, a) => o.has(...a),
  hasOwnProperty: (o, a) => o.hasOwnProperty(...a),
  includes: (o, a) => o.includes(...a),
  indexOf: (o, a) => o.indexOf(...a),
  isPrototypeOf: (o, a) => o.isPrototypeOf(...a),
  join: (o, a) => o.join(...a),
  keys: (o, a) => o.keys(...a),
  lastIndexOf: (o, a) => o.lastIndexOf(...a),
  localeCompare: (o, a) => o.localeCompare(...a),
  map: (o, a) => o.map(...a),
  match: (o, a) => o.match(...a),
  matchAll: (o, a) => o.matchAll(...a),
  normalize: (o, a) => o.normalize(...a),
  padEnd: (o, a) => o.padEnd(...a),
  padStart: (o, a) => o.padStart(...a),
  pop: (o, a) => o.pop(...a),
  propertyIsEnumerable: (o, a) => o.propertyIsEnumerable(...a),
  push: (o, a) => o.push(...a),
  reduce: (o, a) => o.reduce(...a),
  reduceRight: (o, a) => o.reduceRight(...a),
  repeat: (o, a) => o.repeat(...a),
  replace: (o, a) => o.replace(...a),
  replaceAll: (o, a) => o.replaceAll(...a),
  reverse: (o, a) => o.reverse(...a),
  search: (o, a) => o.search(...a),
  set: (o, a) => o.set(...a),
  setDate: (o, a) => o.setDate(...a),
  setFullYear: (o, a) => o.setFullYear(...a),
  setHours: (o, a) => o.setHours(...a),
  setMilliseconds: (o, a) => o.setMilliseconds(...a),
  setMinutes: (o, a) => o.setMinutes(...a),
  setMonth: (o, a) => o.setMonth(...a),
  setSeconds: (o, a) => o.setSeconds(...a),
  setTime: (o, a) => o.setTime(...a),
  setUTCDate: (o, a) => o.setUTCDate(...a),
  setUTCFullYear: (o, a) => o.setUTCFullYear(...a),
  setUTCHours: (o, a) => o.setUTCHours(...a),
  setUTCMilliseconds: (o, a) => o.setUTCMilliseconds(...a),
  setUTCMinutes: (o, a) => o.setUTCMinutes(...a),
  setUTCMonth: (o, a) => o.setUTCMonth(...a),
  setUTCSeconds: (o, a) => o.setUTCSeconds(...a),
  shift: (o, a) => o.shift(...a),
  slice: (o, a) => o.slice(...a),
  some: (o, a) => o.some(...a),
  sort: (o, a) => o.sort(...a),
  splice: (o, a) => o.splice(...a),
  split: (o, a) => o.split(...a),
  startsWith: (o, a) => o.startsWith(...a),
  substr: (o, a) => o.substr(...a),
  substring: (o, a) => o.substring(...a),
  test: (o, a) => o.test(...a),
  then: (o, a) => o.then(...a),
  toDateString: (o, a) => o.toDateString(...a),
  toExponential: (o, a) => o.toExponential(...a),
  toFixed: (o, a) => o.toFixed(...a),
  toISOString: (o, a) => o.toISOString(...a),
  toJSON: (o, a) => o.toJSON(...a),
  toLocaleDateString: (o, a) => o.toLocaleDateString(...a),
  toLocaleLowerCase: (o, a) => o.toLocaleLowerCase(...a),
  toLocaleString: (o, a) => o.toLocaleString(...a),
  toLocaleTimeString: (o, a) => o.toLocaleTimeString(...a),
  toLocaleUpperCase: (o, a) => o.toLocaleUpperCase(...a),
  toLowerCase: (o, a) => o.toLowerCase(...a),
  toPrecision: (o, a) => o.toPrecision(...a),
  toReversed: (o, a) => o.toReversed(...a),
  toSorted: (o, a) => o.toSorted(...a),
  toSpliced: (o, a) => o.toSpliced(...a),
  toString: (o, a) => o.toString(...a),
  toTimeString: (o, a) => o.toTimeString(...a),
  toUTCString: (o, a) => o.toUTCString(...a),
  toUpperCase: (o, a) => o.toUpperCase(...a),
  trim: (o, a) => o.trim(...a),
  trimEnd: (o, a) => o.trimEnd(...a),
  trimStart: (o, a) => o.trimStart(...a),
  unshift: (o, a) => o.unshift(...a),
  valueOf: (o, a) => o.valueOf(...a),
  values: (o, a) => o.values(...a),
  with: (o, a) => o.with(...a),
};
const $$ev_KINDS = {
  string: " at charAt charCodeAt codePointAt concat endsWith includes indexOf lastIndexOf localeCompare match matchAll normalize padEnd padStart repeat replace replaceAll search slice split startsWith substr substring toLocaleLowerCase toLocaleUpperCase toLowerCase toString toUpperCase trim trimEnd trimStart valueOf ",
  list: " at concat copyWithin entries every fill filter find findIndex findLast findLastIndex flat flatMap forEach includes indexOf join keys lastIndexOf map pop push reduce reduceRight reverse shift slice some sort splice toReversed toSorted toSpliced toString unshift values with ",
  number: " toExponential toFixed toLocaleString toPrecision toString valueOf ",
  RegExp: " exec test toString ",
  Date: " getDate getDay getFullYear getHours getMilliseconds getMinutes getMonth getSeconds getTime getTimezoneOffset getUTCDate getUTCDay getUTCFullYear getUTCHours getUTCMilliseconds getUTCMinutes getUTCMonth getUTCSeconds setDate setFullYear setHours setMilliseconds setMinutes setMonth setSeconds setTime setUTCDate setUTCFullYear setUTCHours setUTCMilliseconds setUTCMinutes setUTCMonth setUTCSeconds toDateString toISOString toJSON toLocaleDateString toLocaleString toLocaleTimeString toString toTimeString toUTCString valueOf ",
  Map: " clear delete entries forEach get has keys set values ",
  Set: " add clear delete entries forEach has keys values ",
  Promise: " catch finally then ",
  object: " hasOwnProperty isPrototypeOf propertyIsEnumerable toString valueOf ",
};
const $$ev_STATICS = new Map([
  [Object, { assign: (a) => Object.assign(a[0], ...a.slice(1)), create: (a) => Object.create(a[0], a[1]), defineProperties: (a) => Object.defineProperties(a[0], a[1]), defineProperty: (a) => Object.defineProperty(a[0], a[1], a[2]), entries: (a) => Object.entries(a[0]), freeze: (a) => Object.freeze(a[0]), fromEntries: (a) => Object.fromEntries(a[0]), getOwnPropertyDescriptor: (a) => Object.getOwnPropertyDescriptor(a[0], a[1]), getOwnPropertyNames: (a) => Object.getOwnPropertyNames(a[0]), getOwnPropertySymbols: (a) => Object.getOwnPropertySymbols(a[0]), getPrototypeOf: (a) => Object.getPrototypeOf(a[0]), hasOwn: (a) => Object.hasOwn(a[0], a[1]), is: (a) => Object.is(a[0], a[1]), isExtensible: (a) => Object.isExtensible(a[0]), isFrozen: (a) => Object.isFrozen(a[0]), isSealed: (a) => Object.isSealed(a[0]), keys: (a) => Object.keys(a[0]), preventExtensions: (a) => Object.preventExtensions(a[0]), seal: (a) => Object.seal(a[0]), setPrototypeOf: (a) => Object.setPrototypeOf(a[0], a[1]), values: (a) => Object.values(a[0]) }],
  [Array, { from: (a) => Array.from(a[0], a[1]), isArray: (a) => Array.isArray(a[0]), of: (a) => Array.of(...a) }],
  [String, { fromCharCode: (a) => String.fromCharCode(...a), fromCodePoint: (a) => String.fromCodePoint(...a) }],
  [Number, { isFinite: (a) => Number.isFinite(a[0]), isInteger: (a) => Number.isInteger(a[0]), isNaN: (a) => Number.isNaN(a[0]), isSafeInteger: (a) => Number.isSafeInteger(a[0]), parseFloat: (a) => Number.parseFloat(a[0]), parseInt: (a) => Number.parseInt(a[0], a[1]) }],
  [Date, { UTC: (a) => Date.UTC(...a), now: (a) => Date.now(), parse: (a) => Date.parse(a[0]) }],
  [JSON, { parse: (a) => JSON.parse(a[0], a[1]), stringify: (a) => JSON.stringify(a[0], a[1], a[2]) }],
  [Promise, { all: (a) => Promise.all(a[0]), allSettled: (a) => Promise.allSettled(a[0]), any: (a) => Promise.any(a[0]), race: (a) => Promise.race(a[0]), reject: (a) => Promise.reject(a[0]), resolve: (a) => Promise.resolve(a[0]) }],
  [Symbol, { for: (a) => Symbol.for(a[0]) }],
  [Math, { abs: (a) => Math.abs(a[0]), acos: (a) => Math.acos(a[0]), acosh: (a) => Math.acosh(a[0]), asin: (a) => Math.asin(a[0]), asinh: (a) => Math.asinh(a[0]), atan: (a) => Math.atan(a[0]), atan2: (a) => Math.atan2(a[0], a[1]), atanh: (a) => Math.atanh(a[0]), cbrt: (a) => Math.cbrt(a[0]), ceil: (a) => Math.ceil(a[0]), clz32: (a) => Math.clz32(a[0]), cos: (a) => Math.cos(a[0]), cosh: (a) => Math.cosh(a[0]), exp: (a) => Math.exp(a[0]), expm1: (a) => Math.expm1(a[0]), floor: (a) => Math.floor(a[0]), fround: (a) => Math.fround(a[0]), hypot: (a) => Math.hypot(...a), imul: (a) => Math.imul(a[0], a[1]), log: (a) => Math.log(a[0]), log10: (a) => Math.log10(a[0]), log1p: (a) => Math.log1p(a[0]), log2: (a) => Math.log2(a[0]), max: (a) => Math.max(...a), min: (a) => Math.min(...a), pow: (a) => Math.pow(a[0], a[1]), random: (a) => Math.random(), round: (a) => Math.round(a[0]), sign: (a) => Math.sign(a[0]), sin: (a) => Math.sin(a[0]), sinh: (a) => Math.sinh(a[0]), sqrt: (a) => Math.sqrt(a[0]), tan: (a) => Math.tan(a[0]), tanh: (a) => Math.tanh(a[0]), trunc: (a) => Math.trunc(a[0]) }],
  [Reflect, { apply: (a) => Reflect.apply(a[0], a[1], a[2]), defineProperty: (a) => Reflect.defineProperty(a[0], a[1], a[2]), deleteProperty: (a) => Reflect.deleteProperty(a[0], a[1]), get: (a) => Reflect.get(a[0], a[1]), getPrototypeOf: (a) => Reflect.getPrototypeOf(a[0]), has: (a) => Reflect.has(a[0], a[1]), ownKeys: (a) => Reflect.ownKeys(a[0]), set: (a) => Reflect.set(a[0], a[1], a[2]) }],
  [console, { debug: (a) => console.debug(...a), error: (a) => console.error(...a), info: (a) => console.info(...a), log: (a) => console.log(...a), warn: (a) => console.warn(...a) }],
]);
const $$ev_CONSTANTS = new Map([
  [Math, { E: Math.E, LN10: Math.LN10, LN2: Math.LN2, LOG10E: Math.LOG10E, LOG2E: Math.LOG2E, PI: Math.PI, SQRT1_2: Math.SQRT1_2, SQRT2: Math.SQRT2 }],
  [Number, { EPSILON: Number.EPSILON, MAX_SAFE_INTEGER: Number.MAX_SAFE_INTEGER, MAX_VALUE: Number.MAX_VALUE, MIN_SAFE_INTEGER: Number.MIN_SAFE_INTEGER, MIN_VALUE: Number.MIN_VALUE, NEGATIVE_INFINITY: Number.NEGATIVE_INFINITY, NaN: Number.NaN, POSITIVE_INFINITY: Number.POSITIVE_INFINITY }],
  [Symbol, { iterator: Symbol.iterator, asyncIterator: Symbol.asyncIterator, toPrimitive: Symbol.toPrimitive, toStringTag: Symbol.toStringTag, hasInstance: Symbol.hasInstance }],
]);
const $$ev_PROTOTYPES = new Map([[Object.prototype, "object"], [Array.prototype, "list"], [String.prototype, "string"], [Number.prototype, "number"], [Function.prototype, "function"], [RegExp.prototype, "RegExp"], [Date.prototype, "Date"], [Map.prototype, "Map"], [Set.prototype, "Set"], [Promise.prototype, "Promise"]]);
function $$ev_kind(o) {
  const t = typeof o;
  if (t !== "object") return t;
  if (Array.isArray(o)) return "list";
  return o instanceof RegExp ? "RegExp" : o instanceof Date ? "Date" : o instanceof Map ? "Map" : o instanceof Set ? "Set" : o instanceof Promise ? "Promise" : "object";
}
const $$ev_asValues = new Map();
function $$ev_asValue(id, f) {
  let v = $$ev_asValues.get(id);
  if (v === undefined) { v = f; $$ev_asValues.set(id, v); }
  return v;
}
const $$ev_OF_FUNCTIONS = " call apply bind toString ";
// Those that give their second argument to the function as `this`.
const $$ev_WITH_THIS = " every filter find findIndex findLast findLastIndex flatMap forEach map some ";
// Calls method `k` of the language, or gives `$$ev_LATER` if `o` has none.
function $$ev_method(o, k, a) {
  if (typeof k !== "string") return $$ev_LATER;
  const kind = $$ev_kind(o);
  if (kind === "function") {
    const all = $$ev_STATICS.get(o);
    if (all !== undefined && Object.hasOwn(all, k)) return all[k](a);
    if (k === "call") return o.apply(a[0], a.slice(1));
    if (k === "apply") return o.apply(a[0], a[1] === undefined || a[1] === null ? [] : Array.from(a[1]));
    if (k === "bind") return (...b) => o.apply(a[0], [...a.slice(1), ...b]);
    if (k === "toString") return $$ev_texts.has(o) ? $$ev_texts.get(o) : Function.prototype.toString.call(o);
  } else if (kind === "object") {
    const all = $$ev_STATICS.get(o);
    if (all !== undefined && Object.hasOwn(all, k)) return all[k](a);
  } else if ($$ev_KINDS[kind] !== undefined && $$ev_KINDS[kind].includes(" " + k + " ")) {
    if (a.length > 1 && $$ev_WITH_THIS.includes(" " + k + " ")) { const f = a[0], t = a[1]; return $$ev_METHODS[k](o, [(...b) => f.apply(t, b)]); }
    return $$ev_METHODS[k](o, a);
  }
  if (o !== undefined && o !== null && Object.getPrototypeOf(o) !== null && $$ev_KINDS.object.includes(" " + k + " ")) return $$ev_METHODS[k](o, a);
  return $$ev_LATER;
}
function $$ev_get(o, k) {
  const of = typeof k === "string" && (typeof o === "object" || typeof o === "function") ? $$ev_PROTOTYPES.get(o) : undefined;
  if (of !== undefined && k !== "constructor") {
    if (of === "function" ? k === "call" || k === "apply" || k === "bind" || k === "toString" : $$ev_KINDS[of].includes(" " + k + " ") || $$ev_KINDS.object.includes(" " + k + " "))
      return $$ev_asValue(of + " " + k, function (...a) { const v = of === "object" ? (k === "toString" ? Object.prototype.toString.call(this) : $$ev_METHODS[k](this, a)) : of === "list" && !Array.isArray(this) ? $$ev_METHODS[k](Array.from(this), a) : $$ev_method(this, k, a); return v; });
    return undefined;
  }
  const kind = $$ev_kind(o), plain = kind === "object" || typeof k !== "string";
  // The same function each time.
  if (!plain && (kind === "function" ? $$ev_OF_FUNCTIONS : $$ev_KINDS[kind] || "").includes(" " + k + " ") && !(kind !== "string" && kind !== "number" && Object.hasOwn(o, k))) return $$ev_asValue(kind + " " + k, function (...a) { return $$ev_method(this, k, a); });
  const v = o[k];
  if (v !== undefined || typeof k !== "string") return v;
  const known = $$ev_CONSTANTS.get(o);
  if (known !== undefined && Object.hasOwn(known, k)) return known[k];
  const all = $$ev_STATICS.get(o);
  if (all !== undefined && Object.hasOwn(all, k)) { const f = all[k]; return $$ev_asValue(f, (...a) => f(a)); }
  if (Object.getPrototypeOf(o) !== null && $$ev_KINDS.object.includes(" " + k + " ")) return $$ev_asValue("object " + k, function (...a) { return $$ev_method(this, k, a); });
  return undefined;
}
// `o[k](...a)`
function $$ev_call(o, k, a, what) {
  if (o === undefined || o === null) throw new TypeError("Cannot read properties of " + o + " (reading '" + String(k) + "')");
  if (typeof o === "function" && typeof k === "string" && $$ev_OF_FUNCTIONS.includes(" " + k + " ") && !Object.hasOwn(o, k)) return $$ev_method(o, k, a);
  const kind = $$ev_kind(o);
  if (kind !== "object" && typeof k === "string" && ($$ev_KINDS[kind] || "").includes(" " + k + " ") && (kind === "string" || kind === "number" || !Object.hasOwn(o, k))) return $$ev_method(o, k, a);
  const of = $$ev_PROTOTYPES.get(o), g = of === undefined ? o[k] : undefined;
  if (typeof g === "function" && !($$ev_STATICS.has(o) && Object.hasOwn($$ev_STATICS.get(o), k))) return g.apply(o, a);
  if (g === undefined || typeof g === "function") {
    const v = $$ev_method(o, k, a);
    if (v !== $$ev_LATER) return v;
  }
  throw new TypeError(what + " is not a function");
}
function $$ev_strict(scope) { for (let s = scope; s !== null; s = s.up) if (s.f !== null) return s.f.strict; return false; }
function $$ev_titled(g, f) {
  Object.defineProperty(g, "name", { value: f.name, configurable: true });
  if (f.length > 0) Object.defineProperty(g, "length", { value: f.length, configurable: true });
  $$ev_texts.set(g, f.text);
  return g;
}
const $$ev_texts = new WeakMap();
function $$ev_number(v) { return typeof v === "bigint" ? v : +v; }
function $$ev_set(o, k, v) {
  if (o === undefined || o === null) throw new TypeError("Cannot set properties of " + o + " (setting '" + String(k) + "')");
  o[k] = v;
}
function $$ev_binary(op, a, b) {
  switch (op) {
    case "+": return (env) => a(env) + b(env);
    case "-": return (env) => a(env) - b(env);
    case "*": return (env) => a(env) * b(env);
    case "/": return (env) => a(env) / b(env);
    case "%": return (env) => a(env) % b(env);
    case "**": return (env) => a(env) ** b(env);
    case "===": return (env) => a(env) === b(env);
    case "!==": return (env) => a(env) !== b(env);
    case "==": return (env) => a(env) == b(env);
    case "!=": return (env) => a(env) != b(env);
    case "<": return (env) => a(env) < b(env);
    case ">": return (env) => a(env) > b(env);
    case "<=": return (env) => a(env) <= b(env);
    case ">=": return (env) => a(env) >= b(env);
    case "&&": return (env) => a(env) && b(env);
    case "||": return (env) => a(env) || b(env);
    case "??": return (env) => a(env) ?? b(env);
    case "&": return (env) => a(env) & b(env);
    case "|": return (env) => a(env) | b(env);
    case "^": return (env) => a(env) ^ b(env);
    case "<<": return (env) => a(env) << b(env);
    case ">>": return (env) => a(env) >> b(env);
    case ">>>": return (env) => a(env) >>> b(env);
    case "in": return (env) => { const k = a(env), o = b(env); if (typeof o !== "object" && typeof o !== "function" || o === null) throw new TypeError("Cannot use 'in' operator to search for '" + String(k) + "' in " + String(o)); return k in o; };
    case "instanceof": return (env) => { const x = a(env), c = b(env); if (typeof c !== "function") throw new TypeError("Right-hand side of 'instanceof' is not callable"); return x instanceof c; };
  }
  throw $$ev_not(op);
}
// `new Function(...a)`
function $$ev_function(...a) {
  const body = a.length > 0 ? String(a[a.length - 1]) : "", names = a.slice(0, -1).map((x) => String(x)).join(",");
  return $$ev_read("(function anonymous(" + names + "\n) {\n" + body + "\n})")(null);
}
export { $$ev_function as make };
