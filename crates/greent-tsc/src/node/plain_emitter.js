// `EventEmitter.prototype` for objects that are no instances of the class: what
// they listen to is in their own `_events`, or in that of what they are made
// from. An instance of the class has them in the class, whose own methods do the
// work then, also where the program gave it another method of that name.
function $$emitter_check(f) {
  if (typeof f === "function") return;
  const e = new TypeError("The \"listener\" argument must be of type function. Received " + $$emitter_received(f));
  e.code = "ERR_INVALID_ARG_TYPE";
  throw e;
}
function $$emitter_received(x) {
  if (x === undefined || x === null) return "" + x;
  if (typeof x === "object") return x.constructor && x.constructor.name ? "an instance of " + x.constructor.name : "an object";
  return "type " + typeof x + " (" + (typeof x === "string" ? "'" + x + "'" : String(x)) + ")";
}
function $$emitter_init(x) {
  if (x instanceof $$EMITTER) return;
  if (x._events === undefined || x._events === Object.getPrototypeOf(x)._events) {
    x._events = Object.create(null);
    x._eventsCount = 0;
  }
  x._maxListeners = x._maxListeners || undefined;
}
function $$emitter_add(of, name, f, first) {
  $$emitter_check(f);
  let events = of._events;
  if (events === undefined) {
    events = of._events = Object.create(null);
    of._eventsCount = 0;
  } else if (events.newListener !== undefined) {
    of.emit("newListener", name, f.listener ? f.listener : f);
    events = of._events;
  }
  const old = events[name];
  if (old === undefined) {
    events[name] = f;
    ++of._eventsCount;
  } else if (typeof old === "function") events[name] = first ? [f, old] : [old, f];
  else if (first) old.unshift(f);
  else old.push(f);
  return of;
}
function $$emitter_once(of, name, f) {
  $$emitter_check(f);
  let done = false;
  const g = function (...args) {
    if (done) return undefined;
    of.removeListener(name, g);
    done = true;
    return f.apply(of, args);
  };
  g.listener = f;
  return g;
}
function $$emitter_list(of, name, own) {
  const events = of._events, all = events === undefined ? undefined : events[name];
  if (all === undefined) return [];
  const list = typeof all === "function" ? [all] : all.slice();
  return own ? list.map((f) => f.listener || f) : list;
}
function $$emitter_remove(name, f) {
  if (__ofEmitter(this)) return this.removeListener$own !== undefined ? this.removeListener$own(name, f) : (__nextPlain(), this.removeListener(name, f));
  $$emitter_check(f);
  const events = this._events, all = events === undefined ? undefined : events[name];
  if (all === undefined) return this;
  if (all === f || all.listener === f) {
    this._eventsCount -= 1;
    if (this._eventsCount === 0) this._events = Object.create(null);
    else delete events[name];
    if (events.removeListener) this.emit("removeListener", name, all.listener || f);
  } else if (typeof all !== "function") {
    let at = -1;
    for (let i = all.length - 1; i >= 0; i--) if (all[i] === f || all[i].listener === f) { at = i; break; }
    if (at < 0) return this;
    const left = all.filter((_, i) => i !== at);
    events[name] = left.length === 1 ? left[0] : left;
    if (events.removeListener !== undefined) this.emit("removeListener", name, f);
  }
  return this;
}
function $$emitter_on(name, f) {
  if (__ofEmitter(this)) return this.on$own !== undefined ? this.on$own(name, f) : (__nextPlain(), this.on(name, f));
  return $$emitter_add(this, name, f, false);
}
const $$emitter_proto = {
  _events: undefined,
  _eventsCount: 0,
  _maxListeners: undefined,
  setMaxListeners: function setMaxListeners(n) {
    if (__ofEmitter(this)) return (__nextPlain(), this.setMaxListeners(n));
    this._maxListeners = n; return this;
  },
  getMaxListeners: function getMaxListeners() {
    if (__ofEmitter(this)) return (__nextPlain(), this.getMaxListeners());
    return this._maxListeners === undefined ? 10 : this._maxListeners;
  },
  emit: function emit(name, ...args) {
    if (__ofEmitter(this)) return this.emit$own !== undefined ? this.emit$own(name, ...args) : (__nextPlain(), this.emit(name, ...args));
    const events = this._events, all = events === undefined ? undefined : events[name];
    if (all === undefined) {
      if (name !== "error") return false;
      const e = args[0];
      if (e instanceof Error) throw e;
      const wrong = new Error("Unhandled error. (" + (typeof e === "string" ? "'" + e + "'" : String(e)) + ")");
      wrong.code = "ERR_UNHANDLED_ERROR";
      wrong.context = e;
      throw wrong;
    }
    if (typeof all === "function") all.apply(this, args);
    else for (const f of all.slice()) f.apply(this, args);
    return true;
  },
  addListener: $$emitter_on,
  on: $$emitter_on,
  prependListener: function prependListener(name, f) {
    if (__ofEmitter(this)) return (__nextPlain(), this.prependListener(name, f));
    return $$emitter_add(this, name, f, true);
  },
  once: function once(name, f) {
    if (__ofEmitter(this)) return this.once$own !== undefined ? this.once$own(name, f) : (__nextPlain(), this.once(name, f));
    this.on(name, $$emitter_once(this, name, f)); return this;
  },
  prependOnceListener: function prependOnceListener(name, f) {
    if (__ofEmitter(this)) return (__nextPlain(), this.prependOnceListener(name, f));
    this.prependListener(name, $$emitter_once(this, name, f)); return this;
  },
  removeListener: $$emitter_remove,
  off: $$emitter_remove,
  removeAllListeners: function removeAllListeners(...names) {
    if (__ofEmitter(this)) return this.removeAllListeners$own !== undefined ? this.removeAllListeners$own(...names) : (__nextPlain(), this.removeAllListeners(...names));
    const events = this._events;
    if (events === undefined) return this;
    if (events.removeListener === undefined) {
      if (names.length === 0) {
        this._events = Object.create(null);
        this._eventsCount = 0;
      } else if (events[names[0]] !== undefined) {
        if (--this._eventsCount === 0) this._events = Object.create(null);
        else delete events[names[0]];
      }
      return this;
    }
    if (names.length === 0) {
      for (const k of Reflect.ownKeys(events)) if (k !== "removeListener") this.removeAllListeners(k);
      this.removeAllListeners("removeListener");
      this._events = Object.create(null);
      this._eventsCount = 0;
      return this;
    }
    const all = $$emitter_list(this, names[0], false);
    for (let i = all.length - 1; i >= 0; i--) this.removeListener(names[0], all[i]);
    return this;
  },
  listeners: function listeners(name) {
    if (__ofEmitter(this)) return (__nextPlain(), this.listeners(name));
    return $$emitter_list(this, name, true);
  },
  rawListeners: function rawListeners(name) {
    if (__ofEmitter(this)) return (__nextPlain(), this.rawListeners(name));
    return $$emitter_list(this, name, false);
  },
  listenerCount: function listenerCount(name, f) {
    if (__ofEmitter(this)) return this.listenerCount$own !== undefined ? this.listenerCount$own(name, f) : (__nextPlain(), this.listenerCount(name, f));
    const all = $$emitter_list(this, name, false);
    return f === undefined || f === null ? all.length : all.filter((g) => g === f || g.listener === f).length;
  },
  eventNames: function eventNames() {
    if (__ofEmitter(this)) return (__nextPlain(), this.eventNames());
    return this._eventsCount > 0 ? Reflect.ownKeys(this._events) : [];
  },
};
function $$emitter_is(x) {
  for (let p = x, n = 0; (typeof p === "object" || typeof p === "function") && p !== null && n < 1000; n++) {
    p = Object.getPrototypeOf(p);
    if (p === $$emitter_proto) return true;
  }
  return false;
}
