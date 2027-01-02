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
  const f = (...a: any[]): any => {
    const self: unknown = __takeThis(), f = p.__trap("apply");
    return f === undefined ? __callThis(p.__t, self, a) : __callThis(f, p.__h, [p.__t, self, a]);
  };
  __ofFunctions = __ofFunctions ?? new WeakMap<any, __Proxy>();
  __ofFunctions.set(f, p);
  return f;
}
// The proxies of functions are functions; what is theirs is here.
let __ofFunctions: WeakMap<any, __Proxy> | null = null;
function __asProxy(x: unknown): unknown {
  return __ofFunctions === null || __kind(x) !== 5 ? x : __ofFunctions.get(x) ?? x;
}
function __isFnProxy(x: unknown): boolean { return __ofFunctions !== null && __kind(x) === 5 && __ofFunctions.has(x); }
function __behind(x: unknown): unknown {
  for (let p = __asProxy(x); p instanceof __Proxy && !p.__made; p = __asProxy(x)) x = p.__t;
  return x;
}
function __constructFor(p: __Proxy, a: unknown[], f: unknown): any {
  const trap = p.__made ? undefined : p.__trap("construct");
  if (trap === undefined) return __construct(p.__t, a);
  const x = __callThis(trap, p.__h, [p.__t, a, f]);
  if (__kind(x) < 5) throw new TypeError("proxy [[Construct]] must return an object");
  return x;
}
// `x.name` for a function that is a proxy: whether it is one. The value is in
// `__proxyResult`.
function __proxyRead(x: unknown, name: string): boolean {
  const p = __asProxy(x);
  if (!(p instanceof __Proxy)) return false;
  __proxyResult = p.__read(name, x);
  return true;
}
function __isProxy(x: unknown): boolean { return x instanceof __Proxy || __isFnProxy(x); }
// What a proxy stands for, for `instanceof`.
function __unproxied(x: unknown): unknown {
  x = __asProxy(x);
  while (x instanceof __Proxy) x = x.__made ? x.__h : x.__t;
  return x;
}
function __isList(x: unknown): boolean {
  while (x instanceof __Proxy) { if (x.__made) return false; x = x.__t; }
  return __kind(x) === 6 || __typeName(x) === "RegExpMatchArray" || __typeName(x) === "__List" || __extendsList(x);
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
  const given = x;
  x = __asProxy(x);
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
  if (given !== x && (f === undefined || x.__trap("get") === undefined) && (name === "call" || name === "apply" || name === "bind")) {
    __proxyResult = given;
    return false;
  }
  if (__kind(f) === 5) { __proxyResult = __callThis(f, x, a); return true; }
  if (f !== undefined || (x.__made && __kind(x.__h) === 0)) throw new TypeError(__siteOf(name) + " is not a function");
  __proxyResult = x.__made ? x.__h : x.__t;
  return __proxyCalled(__proxyResult, name, a);
}

// `x[key]`, where a getter has `of` as `this`.
function __readFor(x: unknown, key: string, of: unknown): unknown {
  x = __asProxy(x);
  if (__kind(x) === 0) return undefined;
  if (x instanceof __Proxy) return x.__read(key, of);
  if (__isRecord(x)) return (x as Record<string, unknown>).__read(key, of);
  //%z if (__kind(x) === 5) { const own = __ownOf(x); if (own !== null && key !== "name" && key !== "length") return own.__read(key, of); }
  const v = __property(x, key);
  return v === undefined ? __methodNamed(x, key) : v;
}
function __hasIn(x: unknown, key: string): boolean {
  x = __asProxy(x);
  if (x instanceof __Proxy) return x.__has(key);
  //%z const under = __underOf(x);
  //%z if (under !== undefined && under !== null && !__hasKey(x, key)) return __hasIn(under, key);
  //%w if (__isLate(x, key)) return true;
  //%z if (__kind(x) === 7 && !__isRecord(x) && __methodNamed(x, key) !== undefined) return true;
  //%5 if (x instanceof __Prototype && !x.__plain && __namesInPrototype(__typeNamed(x.__of)) !== "") return __ofObject(key) || !__notInPrototype(__typeNamed(x.__of), key);
  return __kind(x) > 1 && __hasKey(x, key);
}
// Whether a prototype has a setter for `key`, which is then called.
function __inheritedSet(x: unknown, key: string, of: unknown, v: unknown): boolean {
  if (__defining) return false;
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
//%z   //%5 if (__kind(x) >= 6 && !__isRecord(x)) { const more = __moreFor(x); return more === undefined ? undefined : more.__above; }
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
  //%5 const made: any = __setProto(__plainObject(), proto);
  //%5 return about === undefined ? made : __defineAll(made, about);
  //%z if (kind === 7 && name !== "" && name !== "__Record" && name !== "__Proxy") {
  //%z   const o: Record<string, unknown> = {};
  //%z   o.__under = proto;
  //%z   return about === undefined ? o : __defineAll(o, about);
  //%z }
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

// A definition asks no setter of a prototype.
let __defining = false;
function __definedAs(x: unknown, key: string, v: unknown): void { __defining = true; __any___put(x, [key, v]); __defining = false; }
function __define(x: unknown, k: unknown, about: any): unknown {
  const key = __keyText(k);
  if (__kind(x) < 5) throw new TypeError("Object.defineProperty called on non-object");
  if (__kind(about) < 5) throw new TypeError("Property description must be an object: " + __text(about));
  const p = __asProxy(x);
  if (p instanceof __Proxy) { __define(p.__t, key, about); return x; }
  //%q if (__kind(x) === 5) {
  //%q   if (__ownOf(x) === null) { const t: Record<string, unknown> = {}; __setFnTable(x, t); }
  //%q   const own = __ownOf(x);
  //%q   if ((key === "name" || key === "length") && own !== null && !own.__has(key)) own.__define(key, new __Defined(__property(x, key), undefined, undefined, false, false, true));
  //%q   __define(own, key, about);
  //%q   return x;
  //%q }
  if (__kind(x) === 5) throw new TypeError("Object.defineProperty of a function is not supported here");
  const old = __describe(x, key), data = __hasKey(about, "value") || __hasKey(about, "writable");
  // What `about` does not name stays, of an accessor too.
  const get = data || old === undefined || __hasKey(about, "get") ? about.get : old.get, set = data || old === undefined || __hasKey(about, "set") ? about.set : old.set;
  const accessor = old !== undefined && (old.get !== undefined || old.set !== undefined);
  const changes = (): boolean => accessor ? data || !Object.is(get, old.get) || !Object.is(set, old.set) : get !== undefined || set !== undefined || !__truthy(old.writable) && (__truthy(about.writable) || __hasKey(about, "value") && !Object.is(about.value, old.value));
  if (old !== undefined && !__truthy(old.configurable) && (changes() || __truthy(about.configurable) || __hasKey(about, "enumerable") && __truthy(about.enumerable) !== __truthy(old.enumerable))) throw new TypeError("Cannot redefine property: " + key);
  const flag = (name: string): boolean => {
    const given = __property(about, name);
    return given !== undefined || __hasKey(about, name) ? __truthy(given) : old !== undefined && __truthy(__property(old, name));
  };
  const shown = flag("enumerable"), free = flag("writable"), again = flag("configurable");
  const value = __hasKey(about, "value") || __hasKey(about, "get") || __hasKey(about, "set") || old === undefined ? about.value : old.value;
  //%z if (__isRecord(x) && __underOf(x) !== undefined) { (x as Record<string, unknown>).__define(key, new __Defined(value, get, set, shown, free, again)); return x; }
  // An accessor that this instance got becomes a value.
  //%6 { const late = __isRecord(x) || __kind(x) !== 7 ? undefined : __moreOf(x); if (late !== undefined && late.__special && late.__defined(key) !== null) { late.__define(key, new __Defined(value, get, set, shown, free, again)); return x; } }
  if (get === undefined && set === undefined && shown && free && again && (!__isRecord(x) || (x as Record<string, unknown>).__defined(key) === null)) { __definedAs(x, key, value); return x; }
  if (get === undefined && set === undefined && shown && !__isRecord(x)) { __definedAs(x, key, value); return x; }
  //%g if (get === undefined && set === undefined && __kind(x) === 7 && !__isRecord(x)) {
  //%g   __definedAs(x, key, value);
  //%g   const more = __moreOf(x);
  //%g   if (more !== undefined && more.__has(key)) more.__define(key, new __Defined(value, get, set, shown, free, again));
  //%g   return x;
  //%g }
  // Its fields can always be listed and set again.
  if (get === undefined && set === undefined && x instanceof Error) { __definedAs(x, key, value); return x; }
  //%6 if (__lateDefined(x, key, new __Defined(value, get, set, shown, free, again))) return x;
  //%r if (__kind(x) === 6 && !__isIndex(key)) { __putOnList(x, key, value); (__onLists.get(x) as Record<string, unknown>).__define(key, new __Defined(value, get, set, shown, free, again)); return x; }
  if (!__isRecord(x)) throw new TypeError("Object.defineProperty of this object is not supported yet");
  (x as Record<string, unknown>).__define(key, new __Defined(value, get, set, shown, free, again));
  return x;
}
function __defineAll(x: unknown, all: unknown): unknown {
  for (const k of __keysOf(all)) __define(x, k, __property(all, k));
  return x;
}
function __describe(x: unknown, k: unknown): any {
  x = __asProxy(x);
  const key = __keyText(k);
  if (x instanceof __Proxy) return __describe(x.__t, key);
  //%q const own = __kind(x) === 5 ? __ownOf(x) : null;
  //%q if (own !== null && own.__has(key)) return __describe(own, key);
  if (__kind(x) === 5 && (key === "name" || key === "length")) {
    const of: any = { value: __property(x, key), writable: false, enumerable: false, configurable: true };
    return of;
  }
  //%6 const late = __isRecord(x) || __kind(x) !== 7 ? undefined : __moreOf(x);
  //%6 if (late !== undefined && late.__special && late.__has(key)) return __describe(late, key);
  if (x instanceof Error && key === "stack") { const of: any = { get: () => x.stack, set: (v: any) => { const o: any = x; o.stack = v; }, enumerable: false, configurable: true }; return of; }
  if (x instanceof Error && __errorKeys(x).includes(key)) { const of: any = { value: __property(x, key), writable: true, enumerable: false, configurable: true }; return of; }
  if (x instanceof RegExp && key === "lastIndex") { const of: any = { value: x.lastIndex, writable: true, enumerable: false, configurable: false }; return of; }
  const view = x instanceof __Prototype ? __ofViews(x, key) : undefined;
  if (view !== undefined) return view;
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
// The getters in the prototype of all typed arrays.
function __ofViews(p: __Prototype, key: string): any {
  if (typeof p.__of !== "string" || !p.__of.endsWith("TypedArray")) return undefined;
  const tag = key === "@@:Symbol.toStringTag" || key === "@toStringTag";
  if (!tag && key !== "buffer" && key !== "byteLength" && key !== "byteOffset" && key !== "length") return undefined;
  const get = (): any => {
    const t: any = __takeThis();
    const name = __typedTag(t);
    if (tag) return name;
    if (name === undefined) throw new TypeError("Receiver is not a typed array");
    return key === "buffer" ? t.buffer : key === "byteLength" ? t.byteLength : key === "byteOffset" ? t.byteOffset : t.length;
  };
  const of: any = { get, set: undefined, enumerable: false, configurable: true };
  return of;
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
const __prototypes = new Map<unknown, unknown>();
function __noNew(key: string): void { throw new TypeError("changing `" + key + "` of the prototype of a class as the program runs is not supported yet"); }
// What stands for the prototype of `c` (`builtin_protos.rs`). `under` is that
// of the class it extends, and `all` has the name, the value and the accessors
// of each member.
function __asPrototype(c: unknown, under: unknown, all: unknown[][]): any {
  const own: Record<string, unknown> = {};
  for (const m of [["constructor", c] as unknown[]].concat(all)) {
    const get = m.length > 2 ? m[2] : undefined, set = m.length > 3 ? m[3] : undefined;
    own.__define(m[0] as string, new __Defined(m[1], get, set, m.length > 4, get === undefined && set === undefined && m[0] !== "length", m[0] !== "length"));
  }
  own.__closed = true;
  const p = under === undefined ? own : new __Proxy(own, under, true);
  __protoParts.set(p, [under, all]);
  __prototypes.set(__isNative(c) ? "of " + __functionName(c) : c, p);
  return p;
}
const __protoParts = new Map<unknown, unknown[]>();
// The prototype of a class `c` that a function has just made. `base` stands for
// those of all that the same source makes, which has the name `name`.
const __protoWaits = new Map<unknown, [() => unknown, string]>();
function __protoMade(c: unknown, base: () => unknown, name: string): void { __protoWaits.set(c, [base, name]); }
function __protoNew(c: unknown, base: unknown, name: string): unknown {
  const parts = __protoParts.get(base)!;
  let under = parts[0];
  //%Q const table = __ownOf(c), up: unknown = table === null ? undefined : table.__up;
  //%Q if (up !== undefined) under = __prototype(up);
  const p = __asPrototype(c, under, parts[1] as unknown[][]);
  //%w const own = (p instanceof __Proxy ? p.__t : p) as Record<string, unknown>, from = (base instanceof __Proxy ? base.__t : base) as Record<string, unknown>;
  //%w if (from.__taken !== null) {
  //%w   const t: Record<string, unknown> = {}, above = __lateOf(under);
  //%w   t.__behind = above === null ? __protoTable(name) : above;
  //%w   own.__late = t;
  //%w   //%5 __epoch = (__epoch + 1) | 0;
  //%w   own.__taken = from.__taken;
  //%w }
  return p;
}
//%w function __lateOf(p: unknown): Record<string, unknown> | null {
//%w   const own: any = p instanceof __Proxy ? p.__t : p;
//%w   return __isRecord(own) ? (own as Record<string, unknown>).__late : null;
//%w }
// `x` is an instance of the class that `of` holds.
//%w function __protoOn(x: unknown, of: any): void {
//%w   const more = __moreOf(x), late = __lateOf(__prototype(of.f));
//%w   if (more !== undefined && late !== null) more.__behind = late;
//%w   //%5 __epoch = (__epoch + 1) | 0;
//%w }
// The prototype of a class of the language is kept by its name, as there may be
// no value for the class.
function __prototype(c: unknown): unknown {
  //%q const given = __kind(c) === 5 ? __ownOf(c) : null;
  //%q if (given !== null && given.__has("prototype")) return given.__get("prototype");
  const key = __isNative(c) ? "of " + __functionName(c) : c, old = __prototypes.get(key);
  if (old !== undefined) {
    if (key !== c && old instanceof __Prototype && (typeof old.__of === "string" || __classNumber(old.__of) < 0)) old.__of = c;
    return old;
  }
  const wait = __protoWaits.get(c);
  if (wait !== undefined) { __protoWaits.delete(c); return __protoNew(c, wait[0](), wait[1]); }
  const p = new __Prototype(c);
  if (c === "of Object") p.__plain = true;
  __prototypes.set(key, p);
  return p;
}
// That of the class of the language with this name.
function __protoNamed(name: string): unknown { return __prototype("of " + name); }
function __isNative(c: unknown): boolean {
  if (__kind(c) !== 5) return false;
  const n = __classNumber(c);
  if (n >= 0) return __classMember(n, "%extends") === "%";
  for (const k of __natives) if (k[1] === c) return true;
  return false;
}
// The prototype of the prototype of `c`: a class, or "of" and the name of one
// that the program does not name.
function __protoAbove(c: unknown): unknown {
  const n = typeof c === "string" ? -1 : __classNumber(c), up: unknown = n < 0 ? undefined : __classMember(n, "%parent");
  if (up !== undefined) return __prototype(up);
  const above: unknown = n < 0 ? undefined : __classMember(n, "%extends");
  if (typeof above === "string" && above !== "%") return __prototype("above" + above);
  const name = typeof c === "string" ? c.slice(3) : __functionName(c);
  if (typeof c === "string" && c.startsWith("above")) return __protoNamed("Object");
  if (name === "Buffer") return __protoNamed("Uint8Array");
  if (name.endsWith("Array") && name.length > 5 && name !== "TypedArray" && (typeof c === "string" || __isNative(c))) return __protoNamed("TypedArray");
  if (name.endsWith("Error") && name.length > 5 && (typeof c === "string" || __isNative(c))) return __protoNamed("Error");
  return __protoNamed("Object");
}
function __protoOf(x: unknown, c: unknown): unknown {
  if (x === null || x === undefined) throw new TypeError("Cannot convert undefined or null to object");
  x = __asProxy(x);
  if (x instanceof __Prototype && x.__plain) return null;
  if (__isRecord(x) && (x as Record<string, unknown>).__bare) return null;
  if (x instanceof __Proxy) return x.__made ? x.__h : __protoOf(x.__t, c);
  // `Object.prototype`
  if (__isRecord(x) && (x as Record<string, unknown>).__closed) return null;
  //%z if (__underOf(x) !== undefined) return __underOf(x);
  //%5 // A prototype has a `constructor` of its own, which did not make it.
  //%5 if (__isRecord(x)) return __errorAbove(x) ? __protoNamed("Error") : __protoNamed("Object");
  if (x instanceof __Prototype) return __protoAbove(x.__of);
  if (__kind(x) === 5) {
    const n = __classNumber(x), up: unknown = n < 0 ? undefined : __classMember(n, "%parent"), above: unknown = n < 0 ? undefined : __classMember(n, "%extends");
    if (up !== undefined) return up;
    if (typeof above === "string" && above !== "%") throw new TypeError("Object.getPrototypeOf of a class that extends one that is not a value is not supported yet");
    return __protoNamed("Function");
  }
  // The program names `Object`, but not the class of `x`.
  const name = __typeName(x), plain = __kind(x) === 7 && (name === "" || name === "Object" || name === "__Record");
  const p = __prototype(!plain && __functionName(c) === "Object" ? "of " + (__kind(x) === 6 ? "Array" : name) : c);
  if (plain && p instanceof __Prototype) p.__plain = true;
  return p;
}
// `C.isPrototypeOf(x)` of a class.
function __isAbove(c: unknown, x: unknown): boolean {
  if (__kind(c) !== 5) { const f: any = c; return f.isPrototypeOf(x); }
  let n = 0;
  for (let p: unknown = x; __kind(p) === 5 && n < 1000; n++) {
    p = __protoOf(p, undefined);
    if (p === c) return true;
  }
  return false;
}
function __getFor(x: unknown, k: unknown, of: unknown): unknown { return __readFor(x, __keyText(k), of); }
function __setOf(x: unknown, k: unknown, v: unknown): boolean { __any___put(x, [k, v]); return true; }
function __deleteOf(x: unknown, k: unknown): boolean { __any___remove(x, [k]); return true; }
function __defineOf(x: unknown, k: unknown, about: unknown): boolean { __define(x, k, about); return true; }
