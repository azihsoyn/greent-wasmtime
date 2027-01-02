// Classes of the web that Node has as globals, for the files that name them.
const NAME = /^[!#$%&'*+\-.^_`|~0-9A-Za-z]+$/;
function named(name, of) {
  name = `${name}`;
  if (!NAME.test(name)) throw new TypeError("Headers." + of + ": " + name + " is an invalid header name.");
  return name.toLowerCase();
}
function given(value, of) {
  value = `${value}`.replace(/^[\t\n\r ]+|[\t\n\r ]+$/g, "");
  if (/[\0\r\n]|[^\0-\xff]/.test(value)) throw new TypeError("Headers." + of + ": " + value + " is an invalid header value.");
  return value;
}
class Headers {
  #all = [];
  constructor(init = undefined) {
    if (init === undefined) return;
    if (init === null || typeof init !== "object" && typeof init !== "function") throw new TypeError("Headers constructor: init was given by " + (init === null ? "null" : typeof init) + ", which is none of a record and a sequence");
    if (typeof init[Symbol.iterator] === "function") {
      for (const pair of init) {
        const [...p] = pair;
        if (p.length !== 2) throw new TypeError("Headers constructor: expected name/value pair to be length 2, found " + p.length + ".");
        this.append(p[0], p[1]);
      }
    } else for (const k of Object.keys(init)) this.append(k, init[k]);
  }
  append(name, value) { this.#all.push([named(name, "append"), given(value, "append")]); }
  delete(name) { name = named(name, "delete"); this.#all = this.#all.filter((p) => p[0] !== name); }
  get(name) {
    name = named(name, "get");
    const all = this.#all.filter((p) => p[0] === name);
    return all.length === 0 ? null : all.map((p) => p[1]).join(name === "cookie" ? "; " : ", ");
  }
  has(name) { name = named(name, "has"); return this.#all.some((p) => p[0] === name); }
  set(name, value) {
    name = named(name, "set");
    value = given(value, "set");
    const at = this.#all.findIndex((p) => p[0] === name);
    if (at < 0) { this.#all.push([name, value]); return; }
    this.#all = this.#all.filter((p, i) => i <= at || p[0] !== name);
    this.#all[at] = [name, value];
  }
  getSetCookie() { return this.#all.filter((p) => p[0] === "set-cookie").map((p) => p[1]); }
  #sorted() {
    const out = [];
    for (const name of [...new Set(this.#all.map((p) => p[0]))].sort()) {
      if (name === "set-cookie") for (const v of this.getSetCookie()) out.push([name, v]);
      else out.push([name, this.get(name)]);
    }
    return out;
  }
  forEach(f, self = undefined) {
    if (typeof f !== "function") throw new TypeError("Failed to execute 'forEach' on 'Headers': parameter 1 is not of type 'Function'.");
    for (const [k, v] of this.#sorted()) f.call(self, v, k, this);
  }
  *entries() { yield* this.#sorted(); }
  *keys() { for (const p of this.#sorted()) yield p[0]; }
  *values() { for (const p of this.#sorted()) yield p[1]; }
  [Symbol.iterator]() { return this.entries(); }
  get [Symbol.toStringTag]() { return "Headers"; }
}

function invalid(message) { const e = new TypeError("Invalid state: " + message); e.code = "ERR_INVALID_STATE"; return e; }
function deferred() {
  const d = {};
  d.promise = new Promise((yes, no) => { d.resolve = yes; d.reject = no; });
  // What nobody waits for is no error of the program.
  d.promise.catch(() => {});
  return d;
}
// A stream that hands what it is given to a sink, one after the other.
class WritableStream {
  #sink;
  #size;
  #most;
  #queued = 0;
  #state = "writable";
  #error = undefined;
  #last;
  #writer = null;
  #closed = deferred();
  #ready = deferred();
  #closing = false;
  #control;
  #failing = new AbortController();
  constructor(sink = {}, strategy = {}) {
    if (sink === null) sink = {};
    if (sink.type !== undefined) throw new RangeError("The argument 'type' is invalid. Received " + String(sink.type));
    this.#sink = sink;
    this.#size = strategy.size === undefined ? () => 1 : strategy.size;
    this.#most = strategy.highWaterMark === undefined ? 1 : Number(strategy.highWaterMark);
    this.#control = { error: (e) => { this.#fail(e); }, signal: this.#failing.signal };
    const started = sink.start === undefined ? undefined : sink.start(this.#control);
    this.#last = Promise.resolve(started).then(() => {}, (e) => { this.#fail(e); });
    if (this.#most > 0) this.#ready.resolve(undefined);
  }
  #fail(e) {
    if (this.#state !== "writable") return;
    this.#state = "errored";
    this.#error = e;
    this.#closed.reject(e);
    this.#ready.reject(e);
    this.#ready = deferred();
    this.#ready.reject(e);
  }
  #write(chunk) {
    if (this.#state === "errored") return Promise.reject(this.#error);
    if (this.#closing || this.#state === "closed") return Promise.reject(invalid("WritableStream is closed"));
    const size = Number(this.#size(chunk));
    this.#queued += size;
    if (this.#queued >= this.#most && this.#queued - size < this.#most) this.#ready = deferred();
    const done = this.#last.then(async () => {
      if (this.#state === "errored") throw this.#error;
      try {
        if (this.#sink.write !== undefined) await this.#sink.write(chunk, this.#control);
      } catch (e) {
        this.#fail(e);
        throw e;
      }
      this.#queued -= size;
      if (this.#queued < this.#most && this.#queued + size >= this.#most) this.#ready.resolve(undefined);
    });
    this.#last = done.catch(() => {});
    return done;
  }
  #close() {
    if (this.#closing || this.#state === "closed") return Promise.reject(invalid("WritableStream is closed"));
    if (this.#state === "errored") return Promise.reject(invalid("WritableStream is errored"));
    this.#closing = true;
    const done = this.#last.then(async () => {
      if (this.#state === "errored") throw this.#error;
      try {
        if (this.#sink.close !== undefined) await this.#sink.close();
      } catch (e) {
        this.#fail(e);
        throw e;
      }
      this.#state = "closed";
      this.#closed.resolve(undefined);
      this.#ready.resolve(undefined);
    });
    this.#last = done.catch(() => {});
    return done;
  }
  #abort(reason) {
    if (this.#state !== "writable") return Promise.resolve(undefined);
    this.#failing.abort(reason);
    this.#fail(reason);
    return this.#last.then(async () => { if (this.#sink.abort !== undefined) await this.#sink.abort(reason); });
  }
  get locked() { return this.#writer !== null; }
  abort(reason = undefined) { return this.locked ? Promise.reject(invalid("WritableStream is locked")) : this.#abort(reason); }
  close() { return this.locked ? Promise.reject(invalid("WritableStream is locked")) : this.#close(); }
  getWriter() {
    if (this.locked) throw invalid("WritableStream is locked");
    const stream = this, free = () => { if (stream.#writer !== writer) throw invalid("Writer is not bound to a WritableStream"); };
    const writer = {
      get closed() { return stream.#closed.promise; },
      get ready() { return stream.#ready.promise; },
      get desiredSize() { free(); return stream.#state === "errored" ? null : stream.#state === "closed" ? 0 : stream.#most - stream.#queued; },
      write(chunk) { return stream.#writer === writer ? stream.#write(chunk) : Promise.reject(invalid("Writer is not bound to a WritableStream")); },
      close() { return stream.#writer === writer ? stream.#close() : Promise.reject(invalid("Writer is not bound to a WritableStream")); },
      abort(reason = undefined) { return stream.#writer === writer ? stream.#abort(reason) : Promise.reject(invalid("Writer is not bound to a WritableStream")); },
      releaseLock() { if (stream.#writer === writer) stream.#writer = null; },
    };
    this.#writer = writer;
    return writer;
  }
  get [Symbol.toStringTag]() { return "WritableStream"; }
}
export { Headers, WritableStream };
