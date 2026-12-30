// Proxies, `Object.create` and `Object.defineProperty`, joined to the library
// of a program in JavaScript that uses one of them (`reflect.rs`).

// `new Proxy(target, handler)`; and `Object.create(proto)`, where `__t` holds
// the object's own properties and `__h` is the prototype.
class __Proxy {
  __t: unknown;
  __h: any;
  __made: boolean;
  constructor(t: unknown, h: unknown, made: boolean) { this.__t = t; this.__h = h; this.__made = made; }
  __trap(name: string): unknown {
    const f = __property(this.__h, name) ?? __methodOfHandler(this.__h, name);
    if (f === undefined || f === null) return undefined;
    if (__kind(f) !== 5) throw new TypeError(__text(f) + " returned for property '" + name + "' of object '#<Object>' is not a function");
    return f;
  }
  // `of` is the object that a getter has as `this`.
  __read(key: string, of: unknown): unknown {
    if (this.__made) {
      if (__hasKey(this.__t, key)) return __readFor(this.__t, key, of);
      return __readFor(this.__h, key, of);
    }
    const f = __isSymbolKey(key) ? undefined : this.__trap("get");
    return f === undefined ? __readFor(this.__t, key, of) : __callThis(f, this.__h, [this.__t, key, of]);
  }
  __write(key: string, v: unknown): void {
    if (this.__made) {
      if (!__hasKey(this.__t, key) && __inheritedSet(this.__h, key, this, v)) return;
      __any___put(this.__t, [key, v]);
      return;
    }
    const f = __isSymbolKey(key) ? undefined : this.__trap("set");
    if (f === undefined) { __any___put(this.__t, [key, v]); return; }
    if (!__truthy(__callThis(f, this.__h, [this.__t, key, v, this]))) throw new TypeError("'set' on proxy: trap returned falsish for property '" + key + "'");
  }
  __has(key: string): boolean {
    if (this.__made) return __hasKey(this.__t, key) || __hasIn(this.__h, key);
    const f = __isSymbolKey(key) ? undefined : this.__trap("has");
    return f === undefined ? __hasIn(this.__t, key) : __truthy(__callThis(f, this.__h, [this.__t, key]));
  }
  __remove(key: string): boolean {
    const f = this.__made ? undefined : this.__trap("deleteProperty");
    if (f === undefined) { __any___remove(this.__t, [key]); return true; }
    if (!__truthy(__callThis(f, this.__h, [this.__t, key]))) throw new TypeError("'deleteProperty' on proxy: trap returned falsish for property '" + key + "'");
    return true;
  }
  __keys(): string[] {
    const f = this.__made ? undefined : this.__trap("ownKeys");
    if (f === undefined) return __keysOf(this.__t);
    // Only those that the target has are enumerable.
    const out: string[] = [], about = this.__trap("getOwnPropertyDescriptor");
    for (const k of __itemsOf(__callThis(f, this.__h, [this.__t]))) {
      const key = __text(k);
      if (about !== undefined) {
        const d = __callThis(about, this.__h, [this.__t, key]);
        if (d !== undefined && __truthy(__property(d, "enumerable"))) out.push(key);
      } else if (__keysOf(this.__t).includes(key)) out.push(key);
    }
    return out;
  }
  __length(): number { return __asNumber(this.__read("length", this)); }
  // As an object without traps, for JSON.
  __plain(): unknown {
    if (__isList(this)) return __listFrom(this);
    const out: any = {};
    for (const k of this.__keys()) out[k] = this.__read(k, this);
    return out;
  }
}

function __methodOfHandler(h: any, name: string): unknown {
  switch (name) {
    case "get": return h.get;
    case "set": return h.set;
    case "has": return h.has;
    case "deleteProperty": return h.deleteProperty;
    case "ownKeys": return h.ownKeys;
    case "getOwnPropertyDescriptor": return h.getOwnPropertyDescriptor;
    case "apply": return h.apply;
    case "construct": return h.construct;
  }
  return undefined;
}

function __proxy(t: unknown, h: unknown): unknown {
  if (__kind(t) < 5 || __kind(h) < 5) throw new TypeError("Cannot create proxy with a non-object as target or handler");
  if (__kind(t) !== 5) return new __Proxy(t, h, false);
  const p = new __Proxy(t, h, false);
  for (const n of ["get", "set", "has", "construct"]) if (p.__trap(n) !== undefined) throw new TypeError("the trap '" + n + "' of a function is not supported yet");
  return (...a: any[]): any => {
    const f = p.__trap("apply");
    return f === undefined ? __call(t, a) : __callThis(f, h, [t, undefined, a]);
  };
}
function __isProxy(x: unknown): boolean { return x instanceof __Proxy; }
// What a proxy stands for, for `instanceof`.
function __unproxied(x: unknown): unknown {
  while (x instanceof __Proxy) x = x.__made ? x.__h : x.__t;
  return x;
}
function __isList(x: unknown): boolean {
  while (x instanceof __Proxy) { if (x.__made) return false; x = x.__t; }
  return __kind(x) === 6 || __typeName(x) === "RegExpMatchArray" || __typeName(x) === "__List";
}
function __listFrom(p: __Proxy): unknown[] {
  const out: unknown[] = [], n = p.__length();
  for (let i = 0; i < n; i++) out.push(p.__read("" + i, p));
  return out;
}

let __proxyResult: unknown = undefined;
// `x.name(...a)` for a proxy: whether it was called. If not, the call goes to
// what is in `__proxyResult`.
function __proxyCalled(x: unknown, name: string, a: unknown[]): boolean {
  if (!(x instanceof __Proxy)) return false;
  if (__isList(x)) {
    const p = x;
    if (p.__trap("get") !== undefined || p.__trap("set") !== undefined) {
      if (name === "push") {
        let n = p.__length();
        for (const v of a) p.__write("" + n++, v);
        p.__write("length", n);
        __proxyResult = n;
        return true;
      }
      if (["pop", "shift", "unshift", "splice", "sort", "reverse", "fill", "copyWithin"].includes(name)) throw new TypeError(name + " of a proxy of an array is not supported yet");
    }
    __proxyResult = __listFrom(p);
    return false;
  }
  if (name === "hasOwnProperty") { __proxyResult = __hasKey(x, __textAt(a, 0)); return true; }
  const f = x.__read(name, x);
  if (__kind(f) === 5) { __proxyResult = __callThis(f, x, a); return true; }
  if (f !== undefined || (x.__made && __kind(x.__h) === 0)) throw new TypeError(name + " is not a function");
  __proxyResult = x.__made ? x.__h : x.__t;
  return __proxyCalled(__proxyResult, name, a);
}

// `x[key]`, where a getter has `of` as `this`.
function __readFor(x: unknown, key: string, of: unknown): unknown {
  if (__kind(x) === 0) return undefined;
  if (x instanceof __Proxy) return x.__read(key, of);
  if (__isRecord(x)) return (x as Record<string, unknown>).__read(key, of);
  //%z if (__kind(x) === 5) { const own = __ownOf(x); if (own !== null && key !== "name" && key !== "length") return own.__read(key, of); }
  const v = __property(x, key);
  return v === undefined ? __methodNamed(x, key) : v;
}
function __hasIn(x: unknown, key: string): boolean {
  if (x instanceof __Proxy) return x.__has(key);
  //%z const under = __underOf(x);
  //%z if (under !== undefined && under !== null && !__hasKey(x, key)) return __hasIn(under, key);
  return __kind(x) > 1 && __hasKey(x, key);
}
// Whether a prototype has a setter for `key`, which is then called.
function __inheritedSet(x: unknown, key: string, of: unknown, v: unknown): boolean {
  while (x instanceof __Proxy) {
    if (!x.__made) return false;
    if (__hasKey(x.__t, key)) x = x.__t; else x = x.__h;
  }
  //%z if (__kind(x) === 5) x = __ownOf(x);
  //%z const under = __underOf(x);
  //%z if (under !== undefined && under !== null && !__hasKey(x, key)) return __inheritedSet(under, key, of, v);
  return __isRecord(x) && (x as Record<string, unknown>).__setter(key, of, v);
}
//%z function __underOf(x: unknown): unknown {
//%z   if (__kind(x) === 5) x = __ownOf(x);
//%z   return __isRecord(x) ? (x as Record<string, unknown>).__under : undefined;
//%z }
// All that `for...in` goes through.
function __inherited(x: unknown): unknown {
  //%z const under = __underOf(x);
  //%z if (under !== undefined) {
  //%z   const all: any = {};
  //%z   for (const k of __keysOf(x)) all[k] = true;
  //%z   if (under !== null) for (const k of __keysOf(__inherited(under))) all[k] = true;
  //%z   return all;
  //%z }
  if (!(x instanceof __Proxy) || !x.__made) return x;
  const out: any = {};
  for (let o: unknown = x; o instanceof __Proxy; o = o.__h) {
    for (const k of __keysOf(o)) out[k] = true;
    if (o.__made && !(o.__h instanceof __Proxy) && __kind(o.__h) > 1) for (const k of __keysOf(o.__h)) out[k] = true;
    if (!o.__made) break;
  }
  return out;
}

function __create(proto: unknown, about: unknown): unknown {
  const kind = __kind(proto);
  if (kind !== 0 && kind < 5) throw new TypeError("Object prototype may only be an Object or null: " + __text(proto));
  if (proto instanceof __Prototype && proto.__plain) {
    const plain: Record<string, unknown> = {};
    return about === undefined ? plain : __defineAll(plain, about);
  }
  const name = __typeName(proto);
  if (proto instanceof Error) {
    // Another error of the same kind, which has what the first one has now.
    const m = proto.message;
    const e: any = name === "Error" ? new Error(m) : name === "TypeError" ? new TypeError(m) : name === "RangeError" ? new RangeError(m) : name === "SyntaxError" ? new SyntaxError(m) : name === "ReferenceError" ? new ReferenceError(m) : undefined;
    if (e !== undefined) {
      e.name = proto.name;
      for (const k of __keysOf(proto)) __any___put(e, [k, __fieldOf(proto, k)]);
      return about === undefined ? e : __defineAll(e, about);
    }
  }
  if (kind === 5 || kind === 6 || (kind === 7 && name !== "" && name !== "__Record" && name !== "__Proxy")) throw new TypeError("Object.create with this prototype is not supported yet");
  const own: Record<string, unknown> = {};
  if (kind === 0) own.__bare = true;
  if (about !== undefined) __defineAll(own, about);
  return new __Proxy(own, proto, true);
}

// A property that `Object.defineProperty` made and that is not like others.
class __Defined {
  __v: unknown;
  __get: unknown;
  __set: unknown;
  __shown: boolean;
  __free: boolean;
  __again: boolean;
  constructor(v: unknown, get: unknown, set: unknown, shown: boolean, free: boolean, again: boolean) {
    this.__v = v; this.__get = get; this.__set = set; this.__shown = shown; this.__free = free; this.__again = again;
  }
  __accessor(): boolean { return this.__get !== undefined || this.__set !== undefined; }
}

function __define(x: unknown, k: unknown, about: any): unknown {
  const key = __keyText(k);
  if (__kind(x) < 5) throw new TypeError("Object.defineProperty called on non-object");
  if (__kind(about) < 5) throw new TypeError("Property description must be an object: " + __text(about));
  if (x instanceof __Proxy) { __define(x.__t, key, about); return x; }
  //%q if (__kind(x) === 5) {
  //%q   if (__ownOf(x) === null) { const t: Record<string, unknown> = {}; __setFnTable(x, t); }
  //%q   const own = __ownOf(x);
  //%q   if ((key === "name" || key === "length") && own !== null && !own.__has(key)) own.__define(key, new __Defined(__property(x, key), undefined, undefined, false, false, true));
  //%q   __define(own, key, about);
  //%q   return x;
  //%q }
  if (__kind(x) === 5) throw new TypeError("Object.defineProperty of a function is not supported here");
  const old = __describe(x, key), get = about.get, set = about.set;
  if (old !== undefined && !__truthy(old.configurable) && (get !== undefined || set !== undefined || !__truthy(old.writable))) throw new TypeError("Cannot redefine property: " + key);
  const flag = (name: string): boolean => {
    const given = __property(about, name);
    return given !== undefined || __hasKey(about, name) ? __truthy(given) : old !== undefined && __truthy(__property(old, name));
  };
  const shown = flag("enumerable"), free = flag("writable"), again = flag("configurable");
  const value = __hasKey(about, "value") || old === undefined ? about.value : old.value;
  //%z if (__isRecord(x) && __underOf(x) !== undefined) { (x as Record<string, unknown>).__define(key, new __Defined(value, get, set, shown, free, again)); return x; }
  if (get === undefined && set === undefined && shown && free && again && (!__isRecord(x) || (x as Record<string, unknown>).__defined(key) === null)) { __any___put(x, [key, value]); return x; }
  if (get === undefined && set === undefined && shown && !__isRecord(x)) { __any___put(x, [key, value]); return x; }
  //%g if (get === undefined && set === undefined && __kind(x) === 7 && !__isRecord(x)) {
  //%g   __any___put(x, [key, value]);
  //%g   const more = __moreOf(x);
  //%g   if (more !== undefined && more.__has(key)) more.__define(key, new __Defined(value, get, set, shown, free, again));
  //%g   return x;
  //%g }
  // Its fields can always be listed and set again.
  if (get === undefined && set === undefined && x instanceof Error) { __any___put(x, [key, value]); return x; }
  if (!__isRecord(x)) throw new TypeError("Object.defineProperty of this object is not supported yet");
  (x as Record<string, unknown>).__define(key, new __Defined(value, get, set, shown, free, again));
  return x;
}
function __defineAll(x: unknown, all: unknown): unknown {
  for (const k of __keysOf(all)) __define(x, k, __property(all, k));
  return x;
}
function __describe(x: unknown, k: unknown): any {
  const key = __keyText(k);
  if (x instanceof __Proxy) return __describe(x.__t, key);
  //%q const own = __kind(x) === 5 ? __ownOf(x) : null;
  //%q if (own !== null && own.__has(key)) return __describe(own, key);
  if (__kind(x) === 5 && (key === "name" || key === "length")) {
    const of: any = { value: __property(x, key), writable: false, enumerable: false, configurable: true };
    return of;
  }
  if (!__hasKey(x, key)) return undefined;
  const d = __isRecord(x) ? (x as Record<string, unknown>).__defined(key) : null;
  const out: any = {};
  if (d !== null && d.__accessor()) {
    out.get = d.__get;
    out.set = d.__set;
  } else {
    out.value = d !== null ? d.__v : __property(x, key);
    out.writable = d === null || d.__free;
  }
  out.enumerable = d === null || d.__shown;
  out.configurable = d === null || d.__again;
  return out;
}
function __describeAll(x: unknown): unknown {
  const out: any = {};
  for (const k of __isRecord(x) ? (x as Record<string, unknown>).__every() : __keysOf(x)) out[k] = __describe(x, k);
  return out;
}

// `C.prototype`, and what `Object.getPrototypeOf` gives for an instance.
class __Prototype {
  __of: any;
  // Whether it is `Object.prototype`.
  __plain: boolean;
  constructor(c: unknown) { this.__of = c; this.__plain = __kind(c) === 5 && __functionName(c) === "Object"; }
}
const __prototypes = new Map<unknown, __Prototype>();
function __prototype(c: unknown): unknown {
  const old = __prototypes.get(c);
  if (old !== undefined) return old;
  const p = new __Prototype(c);
  __prototypes.set(c, p);
  return p;
}
function __protoOf(x: unknown, c: unknown): unknown {
  if (x instanceof __Prototype && x.__plain) return null;
  if (__isRecord(x) && (x as Record<string, unknown>).__bare) return null;
  if (x instanceof __Proxy) return x.__made ? x.__h : __protoOf(x.__t, c);
  //%z if (__underOf(x) !== undefined) return __underOf(x);
  if (x instanceof __Prototype || __kind(x) === 5) throw new TypeError("Object.getPrototypeOf of a class or a prototype is not supported yet");
  // The program names `Object`, but not the class of `x`.
  const name = __typeName(x), plain = __kind(x) === 7 && (name === "" || name === "Object" || name === "__Record");
  const p = __prototype(!plain && __functionName(c) === "Object" ? "of " + (__kind(x) === 6 ? "Array" : name) : c);
  if (plain && p instanceof __Prototype) p.__plain = true;
  return p;
}
function __getFor(x: unknown, k: unknown, of: unknown): unknown { return __readFor(x, __keyText(k), of); }
function __setOf(x: unknown, k: unknown, v: unknown): boolean { __any___put(x, [k, v]); return true; }
function __deleteOf(x: unknown, k: unknown): boolean { __any___remove(x, [k]); return true; }
function __defineOf(x: unknown, k: unknown, about: unknown): boolean { __define(x, k, about); return true; }
