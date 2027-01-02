// `node:stream`. The order of events is that of Node's streams, whose states
// have the same names here.
import { EventEmitter } from "node:events";

type Callback = (error?: any, value?: any) => void;

const later = (f: () => void): void => { __loop.tick(f); };

class StreamError extends Error {
  code: string;
  constructor(code: string, message: string) { super(message); this.code = code; }
}
const ended = (): StreamError => new StreamError("ERR_STREAM_WRITE_AFTER_END", "write after end");
const gone = (name: string): StreamError => new StreamError("ERR_STREAM_DESTROYED", "Cannot call " + name + " after a stream was destroyed");
const early = (): StreamError => new StreamError("ERR_STREAM_PREMATURE_CLOSE", "Premature close");
const without = (name: string): StreamError => new StreamError("ERR_METHOD_NOT_IMPLEMENTED", "The " + name + " method is not implemented");

const bytesOf = (chunk: any, encoding: string | undefined): Buffer => {
  if (typeof chunk === "string") return Buffer.from(chunk, (encoding === undefined || encoding === "buffer" ? "utf8" : encoding) as "utf8");
  if (chunk instanceof Buffer) return chunk;
  if (chunk instanceof Uint8Array) return Buffer.from(chunk);
  const e = new TypeError("The \"chunk\" argument must be of type string or an instance of Buffer, TypedArray, or DataView. Received " + (chunk === undefined ? "undefined" : typeof chunk === "object" ? "an instance of Object" : "type " + typeof chunk + " (" + __inspect(chunk) + ")"));
  throw e;
};

const joined = (parts: any[]): Buffer => Buffer.concat(parts.map((p) => p as Buffer));

// Bytes as text, where a character can go on in the next ones.
class Decoder {
  #begun: Buffer = Buffer.alloc(0);
  #encoding: string;
  constructor(encoding: string) { this.#encoding = encoding; }
  write(part: Buffer): string {
    if (this.#encoding !== "utf8" && this.#encoding !== "utf-8") return part.toString(this.#encoding as "utf8");
    const all = this.#begun.length === 0 ? part : Buffer.concat([this.#begun, part]);
    let end = all.length, at = end - 1;
    while (at >= 0 && end - at < 4 && (all[at] & 0xc0) === 0x80) at--;
    if (at >= 0 && all[at] >= 0xc0 && end - at < (all[at] >= 0xf0 ? 4 : all[at] >= 0xe0 ? 3 : 2)) end = at;
    this.#begun = all.subarray(end);
    return all.toString("utf8", 0, end);
  }
  end(): string {
    const left = this.#begun.toString("utf8");
    this.#begun = Buffer.alloc(0);
    return left;
  }
}

class ReadState {
  list: any[] = [];
  first: number = 0;
  length: number = 0;
  most: number = 65536;
  objects: boolean = false;
  flowing: boolean | null = null;
  ended: boolean = false;
  endEmitted: boolean = false;
  reading: boolean = false;
  sync: boolean = true;
  needReadable: boolean = false;
  emittedReadable: boolean = false;
  readableListening: boolean = false;
  resumeScheduled: boolean = false;
  readingMore: boolean = false;
  paused: boolean = false;
  did: boolean = false;
  decoder: Decoder | null = null;
  encoding: string | null = null;
  pipes: Pipe[] = [];
  waits: any[] = [];
}

class Waiting {
  chunk: any;
  encoding: string;
  done: Callback;
  constructor(chunk: any, encoding: string, done: Callback) { this.chunk = chunk; this.encoding = encoding; this.done = done; }
}

class WriteState {
  most: number = 65536;
  objects: boolean = false;
  decode: boolean = true;
  length: number = 0;
  size: number = 0;
  writing: boolean = false;
  sync: boolean = false;
  needDrain: boolean = false;
  ending: boolean = false;
  ended: boolean = false;
  finished: boolean = false;
  prefinished: boolean = false;
  finalCalled: boolean = false;
  corked: number = 0;
  pending: number = 0;
  clearing: boolean = false;
  done: Callback | null = null;
  waiting: Waiting[] = [];
  onFinished: Callback[] = [];
  encoding: string = "utf8";
}

// `s._readableState` and `s._writableState`, which older packages look at.
class ReadView {
  #of: Readable;
  #r: ReadState;
  constructor(of: Readable, r: ReadState) { this.#of = of; this.#r = r; }
  get objectMode(): boolean { return this.#r.objects; }
  set objectMode(on: boolean) { this.#r.objects = on; }
  get highWaterMark(): number { return this.#r.most; }
  set highWaterMark(most: number) { this.#r.most = most; }
  get length(): number { return this.#r.length; }
  get flowing(): boolean | null { return this.#r.flowing; }
  get ended(): boolean { return this.#r.ended; }
  get endEmitted(): boolean { return this.#r.endEmitted; }
  get reading(): boolean { return this.#r.reading; }
  get needReadable(): boolean { return this.#r.needReadable; }
  get encoding(): string | null { return this.#r.encoding; }
  get destroyed(): boolean { return this.#of.destroyed; }
  get closed(): boolean { return this.#of.closed; }
  get errored(): any { return this.#of.errored; }
}

class WriteView {
  #of: Readable;
  #w: WriteState;
  constructor(of: Readable, w: WriteState) { this.#of = of; this.#w = w; }
  get objectMode(): boolean { return this.#w.objects; }
  set objectMode(on: boolean) { this.#w.objects = on; }
  get highWaterMark(): number { return this.#w.most; }
  set highWaterMark(most: number) { this.#w.most = most; }
  get length(): number { return this.#w.length; }
  get corked(): number { return this.#w.corked; }
  get needDrain(): boolean { return this.#w.needDrain; }
  get ending(): boolean { return this.#w.ending; }
  get ended(): boolean { return this.#w.ended; }
  get prefinished(): boolean { return this.#w.prefinished; }
  get finished(): boolean { return this.#w.finished; }
  get decodeStrings(): boolean { return this.#w.decode; }
  get defaultEncoding(): string { return this.#w.encoding; }
  get destroyed(): boolean { return this.#of.destroyed; }
  get closed(): boolean { return this.#of.closed; }
  get errored(): any { return this.#of.errored; }
}

type Common = { highWaterMark?: number; objectMode?: boolean; emitClose?: boolean; autoDestroy?: boolean };

export type ReadableOptions = Common & {
  encoding?: string | null;
  read?(this: Readable, size: number): void;
  destroy?(this: Readable, error: Error | null, callback: (error?: Error | null) => void): void;
};

// What streams were before there was a `Readable`: `util.inherits(X, Stream)`
// gives a class that emits "data" itself.
export class Stream extends EventEmitter {
  static get default(): any { return Stream; }
  pipe<T>(to: T, options?: { end?: boolean }): T {
    passes(this, to, options?.end ?? true);
    return to;
  }
}

function passes(source: any, dest: any, ends: boolean): void {
  let ended = false;
  const data = (chunk: any) => { if (dest.writable && dest.write(chunk) === false && typeof source.pause === "function") source.pause(); };
  const drain = () => { if (source.readable && typeof source.resume === "function") source.resume(); };
  const end = () => { if (!ended) { ended = true; dest.end(); } };
  const close = () => { if (!ended) { ended = true; if (typeof dest.destroy === "function") dest.destroy(); } };
  const failed = (of: any) => (error: any) => { clean(); if (of.listenerCount("error") === 0) of.emit("error", error); };
  const onSource = failed(source), onDest = failed(dest);
  const clean = () => {
    for (const [name, f] of [["data", data], ["end", end], ["close", close], ["error", onSource], ["end", clean], ["close", clean]] as [string, any][]) source.off(name, f);
    for (const [name, f] of [["drain", drain], ["error", onDest], ["close", clean]] as [string, any][]) dest.off(name, f);
  };
  source.on("data", data);
  dest.on("drain", drain);
  if (ends) {
    source.on("end", end);
    source.on("close", close);
  }
  source.prependListener("error", onSource);
  dest.prependListener("error", onDest);
  source.on("end", clean);
  source.on("close", clean);
  dest.on("close", clean);
  dest.emit("pipe", source);
}

export class Readable extends Stream {
  _r: ReadState | null = null;
  _w: WriteState | null = null;
  destroyed: boolean = false;
  closed: boolean = false;
  errored: any = null;
  _closes: boolean = true;
  _closeSaid: boolean = false;
  _errorSaid: boolean = false;
  _auto: boolean = true;
  _halfOpen: boolean = true;
  #read: ((size: number) => void) | null = null;
  #destroy: ((error: Error | null, callback: Callback) => void) | null = null;

  constructor(options?: ReadableOptions) {
    super();
    this._r = new ReadState();
    if (options !== undefined) {
      this._common(options.emitClose, options.autoDestroy);
      this._readSide(options.objectMode, options.highWaterMark, options.encoding);
      const { read, destroy } = options;
      if (read !== undefined) this._reads((size) => read.call(this, size));
      if (destroy !== undefined) this._destroys((error, callback) => destroy.call(this, error, callback));
    }
  }
  _common(emitClose: boolean | undefined, autoDestroy: boolean | undefined): void {
    this._closes = emitClose ?? true;
    this._auto = autoDestroy ?? true;
  }
  _readSide(objects: boolean | undefined, most: number | undefined, encoding: string | null | undefined): void {
    const r = this._r!;
    r.objects = objects ?? false;
    r.most = most ?? (r.objects ? 16 : 65536);
    if (encoding !== undefined && encoding !== null) this.setEncoding(encoding);
  }
  _reads(f: (size: number) => void): void { this.#read = f; }
  _destroys(f: (error: Error | null, callback: Callback) => void): void { this.#destroy = f; }

  get readable(): boolean { const r = this._r; return r !== null && !this.destroyed && this.errored === null && !r.endEmitted; }
  get _readableState(): ReadView | undefined { const r = this._r; return r === null ? undefined : new ReadView(this, r); }
  get _writableState(): WriteView | undefined { const w = this._w; return w === null ? undefined : new WriteView(this, w); }
  get readableEnded(): boolean { return this._r?.endEmitted ?? false; }
  get readableFlowing(): boolean | null { return this._r?.flowing ?? null; }
  get readableLength(): number { return this._r?.length ?? 0; }
  get readableHighWaterMark(): number { return this._r?.most ?? 0; }
  get readableObjectMode(): boolean { return this._r?.objects ?? false; }
  get readableEncoding(): string | null { return this._r?.encoding ?? null; }

  _read(size: number): void {
    if (this.#read === null) throw without("_read()");
    this.#read(size);
  }
  _destroy(error: Error | null, callback: (error?: Error | null) => void): void {
    if (this.#destroy === null) callback(error);
    else this.#destroy(error, callback);
  }

  push(chunk: any, encoding?: string): boolean { return this.#add(chunk, encoding, false); }
  unshift(chunk: any, encoding?: string): boolean { return this.#add(chunk, encoding, true); }
  #add(chunk: any, encoding: string | undefined, front: boolean): boolean {
    const r = this._r!;
    if (chunk === null) {
      r.reading = false;
      this.#noMore();
      return false;
    }
    let part: any = chunk;
    if (!r.objects) {
      try { part = bytesOf(chunk, encoding); } catch (e) { this._fail(e); return false; }
      if ((part as Buffer).length === 0) {
        if (!front) { r.reading = false; this.#more(); }
        return this.#wants();
      }
      if (r.decoder !== null) {
        part = r.decoder.write(part as Buffer);
        if (part === "") { r.reading = false; this.#more(); return this.#wants(); }
      }
    }
    if (front) {
      if (r.endEmitted) this._fail(new StreamError("ERR_STREAM_UNSHIFT_AFTER_END_EVENT", "stream.unshift() after end event"));
      else if (this.destroyed || this.errored !== null) return false;
      else this.#keep(part, true);
    } else if (r.ended) {
      this._fail(new StreamError("ERR_STREAM_PUSH_AFTER_EOF", "stream.push() after EOF"));
    } else if (this.destroyed || this.errored !== null) {
      return false;
    } else {
      r.reading = false;
      this.#keep(part, false);
    }
    return this.#wants();
  }
  #wants(): boolean { const r = this._r!; return !r.ended && (r.length < r.most || r.length === 0); }
  #sizeOf(part: any): number { return this._r!.objects ? 1 : typeof part === "string" ? part.length : (part as Buffer).length; }
  #keep(part: any, front: boolean): void {
    const r = this._r!;
    if (r.flowing === true && r.length === 0 && !r.sync && this.listenerCount("data") > 0) {
      r.waits = [];
      r.did = true;
      this.emit("data", part);
    } else {
      r.length += this.#sizeOf(part);
      if (!front) r.list.push(part);
      else if (r.first > 0) r.list[--r.first] = part;
      else r.list.unshift(part);
      if (r.needReadable) this.#sayReadable();
    }
    this.#more();
  }
  #noMore(): void {
    const r = this._r!;
    if (r.ended) return;
    if (r.decoder !== null) {
      const left = r.decoder.end();
      if (left !== "") { r.list.push(left); r.length += left.length; }
    }
    r.ended = true;
    if (r.sync) this.#sayReadable();
    else {
      r.needReadable = false;
      r.emittedReadable = true;
      this.#readableNow();
    }
  }
  #sayReadable(): void {
    const r = this._r!;
    r.needReadable = false;
    if (!r.emittedReadable) {
      r.emittedReadable = true;
      later(() => this.#readableNow());
    }
  }
  #readableNow(): void {
    const r = this._r!;
    if (!this.destroyed && this.errored === null && (r.length > 0 || r.ended)) {
      this.emit("readable");
      r.emittedReadable = false;
    }
    r.needReadable = r.flowing !== true && !r.ended && r.length <= r.most;
    this.#flow();
  }
  #more(): void {
    const r = this._r!;
    if (r.readingMore) return;
    r.readingMore = true;
    later(() => {
      while (!r.reading && !r.ended && (r.length < r.most || (r.flowing === true && r.length === 0))) {
        const before = r.length;
        this.read(0);
        if (before === r.length) break;
      }
      r.readingMore = false;
    });
  }
  #count(n: number | undefined): number {
    const r = this._r!;
    if (n !== undefined && n <= 0 || r.length === 0 && r.ended) return 0;
    if (r.objects) return 1;
    if (n === undefined) return r.length > 0 ? this.#sizeOf(r.list[r.first]) : 0;
    if (n <= r.length) return n;
    return r.ended ? r.length : 0;
  }
  #next(): any {
    const r = this._r!;
    const part = r.list[r.first];
    r.list[r.first] = undefined;
    r.first++;
    if (r.first === r.list.length) { r.list = []; r.first = 0; }
    else if (r.first > 1024 && r.first * 2 > r.list.length) { r.list = r.list.slice(r.first); r.first = 0; }
    return part;
  }
  #take(n: number): any {
    const r = this._r!;
    if (r.length === 0) return null;
    if (r.objects) return this.#next();
    if (this.#sizeOf(r.list[r.first]) === n) return this.#next();
    if (n >= r.length) {
      const all = r.list.slice(r.first);
      r.list = [];
      r.first = 0;
      return r.decoder !== null ? all.join("") : joined(all);
    }
    const parts: any[] = [];
    let left = n;
    while (left > 0) {
      const size = this.#sizeOf(r.list[r.first]);
      if (size <= left) { parts.push(this.#next()); left -= size; continue; }
      const part = r.list[r.first];
      if (typeof part === "string") { parts.push(part.slice(0, left)); r.list[r.first] = part.slice(left); }
      else { parts.push((part as Buffer).subarray(0, left)); r.list[r.first] = (part as Buffer).subarray(left); }
      left = 0;
    }
    return r.decoder !== null ? parts.join("") : joined(parts);
  }
  read(size?: number): any {
    const r = this._r!;
    if (size !== undefined && size > r.most) r.most = size;
    if (size !== 0) r.emittedReadable = false;
    if (size === 0 && r.needReadable && ((r.most !== 0 ? r.length >= r.most : r.length > 0) || r.ended)) {
      if (r.length === 0 && r.ended) this.#over(); else this.#sayReadable();
      return null;
    }
    let n = this.#count(size);
    if (n === 0 && r.ended) {
      if (r.length === 0) this.#over();
      return null;
    }
    let asks = r.needReadable;
    if (r.length === 0 || r.length - n < r.most) asks = true;
    if (r.ended || r.reading || this.destroyed || this.errored !== null) asks = false;
    else if (asks) {
      r.reading = true;
      r.sync = true;
      if (r.length === 0) r.needReadable = true;
      try { this._read(r.most); } catch (e) { this._fail(e); }
      r.sync = false;
      if (!r.reading) n = this.#count(size);
    }
    const part = n > 0 ? this.#take(n) : null;
    if (part === null) { r.needReadable = r.length <= r.most; n = 0; }
    else { r.length -= n; r.waits = []; }
    if (r.length === 0) {
      if (!r.ended) r.needReadable = true;
      if (size !== n && r.ended) this.#over();
    }
    if (part !== null && this.errored === null && !this._closeSaid) { r.did = true; this.emit("data", part); }
    return part;
  }
  #over(): void {
    const r = this._r!;
    if (r.endEmitted) return;
    r.ended = true;
    later(() => {
      if (this.errored !== null || this._closeSaid || r.endEmitted || r.length !== 0) return;
      r.endEmitted = true;
      this.emit("end");
      const w = this._w;
      if (w !== null && !this._halfOpen) later(() => { if (!w.ending && !this.destroyed) (this as unknown as Writable).end(); });
      else if (this._auto && (w === null || w.finished)) this.destroy();
    });
  }
  #flow(): void {
    const r = this._r!;
    while (r.flowing === true && this.read() !== null);
  }

  setEncoding(encoding: string): this {
    const r = this._r!;
    r.decoder = new Decoder(encoding);
    r.encoding = encoding;
    if (r.length > 0) {
      let text = "";
      for (const part of r.list.slice(r.first)) text += r.decoder.write(part as Buffer);
      r.list = text === "" ? [] : [text];
      r.first = 0;
      r.length = text.length;
    }
    return this;
  }
  on(name: string, f: (...args: any[]) => any): this {
    super.on(name, f);
    const r = this._r;
    if (r === null) return this;
    if (name === "data") {
      r.readableListening = this.listenerCount("readable") > 0;
      if (r.flowing !== false) this.resume();
    } else if (name === "readable" && !r.endEmitted && !r.readableListening) {
      r.readableListening = r.needReadable = true;
      r.flowing = false;
      r.emittedReadable = false;
      if (r.length > 0) this.#sayReadable();
      else if (!r.reading) later(() => { this.read(0); });
    }
    return this;
  }
  addListener(name: string, f: (...args: any[]) => any): this { return this.on(name, f); }
  once(name: string, f: (...args: any[]) => any): this {
    super.once(name, f);
    if (this._r !== null && (name === "data" || name === "readable")) {
      // What `on` does besides.
      const nothing = (): void => {};
      this.on(name, nothing);
      super.removeListener(name, nothing);
    }
    return this;
  }
  removeListener(name: string, f: (...args: any[]) => any): this {
    super.removeListener(name, f);
    if (name === "readable" && this._r !== null) later(() => this.#listens());
    return this;
  }
  #listens(): void {
    const r = this._r!;
    r.readableListening = this.listenerCount("readable") > 0;
    if (r.resumeScheduled && !r.paused) r.flowing = true;
    else if (this.listenerCount("data") > 0) this.resume();
    else if (!r.readableListening) r.flowing = null;
  }
  resume(): this {
    const r = this._r!;
    if (r.flowing !== true) {
      r.flowing = !r.readableListening;
      if (!r.resumeScheduled) {
        r.resumeScheduled = true;
        later(() => {
          if (!r.reading) this.read(0);
          r.resumeScheduled = false;
          this.emit("resume");
          this.#flow();
          if (r.flowing === true && !r.reading) this.read(0);
        });
      }
    }
    r.paused = false;
    return this;
  }
  pause(): this {
    const r = this._r!;
    if (r.flowing !== false) { r.flowing = false; this.emit("pause"); }
    r.paused = true;
    return this;
  }
  isPaused(): boolean { return this._r!.paused || this._r!.flowing === false; }

  pipe<T>(to: T, options?: { end?: boolean }): T {
    this._pipes(to, options?.end ?? true);
    return to;
  }
  _pipes(to: any, end: boolean): void {
    const pipe = new Pipe(this, to, end);
    this._r!.pipes.push(pipe);
    pipe.start();
  }
  unpipe(to?: any): this {
    const r = this._r!;
    const off = r.pipes.filter((p) => to === undefined || p.to === to);
    if (off.length === 0) return this;
    r.pipes = r.pipes.filter((p) => !off.includes(p));
    if (r.pipes.length === 0) this.pause();
    for (const p of off) p.stop();
    return this;
  }

  _fail(e: any): void {
    if (this.destroyed) return;
    if (this._auto) this.destroy(e);
    else {
      this.errored ??= e;
      later(() => this.#sayError(e));
    }
  }
  #sayError(e: any): void {
    if (this._errorSaid) return;
    this._errorSaid = true;
    this.emit("error", e);
  }
  destroy(error?: any): this {
    if (this.destroyed) return this;
    const e: any = error ?? null;
    if (e !== null) this.errored ??= e;
    this.destroyed = true;
    let called = false;
    const done = (got?: any): void => {
      if (called) return;
      called = true;
      const why: any = got ?? null;
      if (why !== null) this.errored ??= why;
      this.closed = true;
      later(() => {
        if (why !== null) this.#sayError(why);
        this._closeSaid = true;
        if (this._closes) this.emit("close");
      });
    };
    try { this._destroy(e, done); } catch (thrown) { done(thrown); }
    const w = this._w;
    if (w !== null && (w.waiting.length > 0 || w.onFinished.length > 0)) later(() => this._dropWaiting());
    return this;
  }
  // Tells those that wait to write that nothing will be written.
  _dropWaiting(): void {
    const w = this._w!;
    if (w.writing) return;
    const all = w.waiting;
    w.waiting = [];
    for (const one of all) {
      w.length -= w.objects ? 1 : (one.chunk as Buffer).length;
      one.done(this.errored ?? gone("write"));
    }
    const ends = w.onFinished;
    w.onFinished = [];
    for (const f of ends) f(this.errored ?? gone("end"));
  }

  async *[Symbol.asyncIterator](): AsyncGenerator<any, void, unknown> {
    let wake: (() => void) | null = null;
    let over = false, why: any = null;
    const next = (): void => { const f = wake; wake = null; f?.(); };
    this.on("readable", next);
    const stop = finishes(this, { writable: false }, (e?: any) => { over = true; why = e ?? null; next(); });
    try {
      while (true) {
        const part: any = this.destroyed ? null : this.read();
        if (part !== null) yield part;
        else if (why !== null) throw why;
        else if (over) return;
        else await new Promise<void>((resolve) => { wake = resolve; });
      }
    } finally {
      stop();
      this.removeListener("readable", next);
      if (!this.destroyed) this.destroy();
    }
  }

  async toArray(): Promise<any[]> {
    const out: any[] = [];
    for await (const x of this) out.push(x);
    return out;
  }
  async forEach(f: (x: any, options?: any) => any): Promise<void> { for await (const x of this) await f(x); }
  async reduce(f: (sum: any, x: any, options?: any) => any, ...start: any[]): Promise<any> {
    let sum: any = start[0], empty = start.length === 0;
    for await (const x of this) {
      if (empty) { sum = x; empty = false; } else sum = await f(sum, x);
    }
    if (empty) throw new TypeError("Reduce of an empty stream requires an initial value");
    return sum;
  }
  map(f: (x: any, options?: any) => any): Readable {
    const from = this;
    return Readable.from((async function* () { for await (const x of from) yield await f(x); })());
  }
  filter(f: (x: any, options?: any) => any): Readable {
    const from = this;
    return Readable.from((async function* () { for await (const x of from) if (await f(x)) yield x; })());
  }
  take(n: number): Readable {
    const from = this;
    return Readable.from((async function* () {
      let left = n;
      if (left <= 0) return;
      for await (const x of from) { yield x; if (--left <= 0) return; }
    })());
  }

  static from(items: any, options?: ReadableOptions): Readable {
    const objects = options?.objectMode ?? true;
    const most = options?.highWaterMark ?? (objects ? 1 : 65536);
    const out = new Readable({ objectMode: objects, highWaterMark: most, encoding: options?.encoding });
    if (typeof items === "string" || items instanceof Uint8Array) {
      out._reads(() => { out.push(items); out.push(null); });
      return out;
    }
    const parts = __async_each(items);
    // One that is not async gives what it has at once.
    const each = parts.each;
    let busy = false;
    const pull = async (): Promise<void> => {
      try {
        while (true) {
          let x: any = undefined, more = true;
          if (each !== null) {
            more = each.__more();
            if (more) x = each.__value();
            if (x instanceof Promise) x = await x;
          } else {
            const got = await parts.next();
            more = got.done !== true;
            if (more) x = got.value;
          }
          if (!more) { out.push(null); return; }
          if (x === null) { busy = false; throw new StreamError("ERR_STREAM_NULL_VALUES", "May not write null values to stream"); }
          if (!out.push(x)) { busy = false; return; }
        }
      } catch (e) { out.destroy(e); }
    };
    out._reads(() => { if (!busy) { busy = true; pull(); } });
    out._destroys((error, callback) => {
      Promise.resolve(parts.return()).then(() => later(() => callback(error)), (e) => later(() => callback(e ?? error)));
    });
    return out;
  }
}

type WriteCallback = (error?: Error | null) => void;

export type WritableOptions = Common & {
  decodeStrings?: boolean;
  defaultEncoding?: string;
  write?(this: Writable, chunk: any, encoding: string, callback: WriteCallback): void;
  final?(this: Writable, callback: WriteCallback): void;
  destroy?(this: Writable, error: Error | null, callback: WriteCallback): void;
};

// A `Duplex` is one of these and also a `Readable`, so the methods for
// reading are here too. Without `_r` they do nothing.
export class Writable extends Readable {
  #write: ((chunk: any, encoding: string, callback: WriteCallback) => void) | null = null;
  #final: ((callback: WriteCallback) => void) | null = null;
  // Whether the `_final` that was called is the one here, without a function.
  #none: boolean = false;

  constructor(options?: WritableOptions) {
    super();
    this._r = null;
    this._w = new WriteState();
    if (options !== undefined) {
      this._common(options.emitClose, options.autoDestroy);
      this._writeSide(options.objectMode, options.highWaterMark, options.decodeStrings, options.defaultEncoding);
      const { write, final, destroy } = options;
      if (write !== undefined) this._writes((chunk, encoding, callback) => write.call(this, chunk, encoding, callback));
      if (final !== undefined) this._ends((callback) => final.call(this, callback));
      if (destroy !== undefined) this._destroys((error, callback) => destroy.call(this, error, callback));
    }
  }
  pipe<T>(to: T, options?: { end?: boolean }): T {
    this._fail(new StreamError("ERR_STREAM_CANNOT_PIPE", "Cannot pipe, not readable"));
    return to;
  }
  _writeSide(objects: boolean | undefined, most: number | undefined, decode: boolean | undefined, encoding: string | undefined): void {
    const w = this._w!;
    w.objects = objects ?? false;
    w.most = most ?? (w.objects ? 16 : 65536);
    w.decode = decode ?? true;
    if (encoding !== undefined) w.encoding = encoding;
  }
  _writes(f: (chunk: any, encoding: string, callback: WriteCallback) => void): void { this.#write = f; }
  _ends(f: (callback: WriteCallback) => void): void { this.#final = f; }

  get writable(): boolean { const w = this._w; return w !== null && !this.destroyed && this.errored === null && !w.ending; }
  get writableEnded(): boolean { return this._w?.ending ?? false; }
  get writableFinished(): boolean { return this._w?.finished ?? false; }
  get writableLength(): number { return this._w?.length ?? 0; }
  get writableHighWaterMark(): number { return this._w?.most ?? 0; }
  get writableObjectMode(): boolean { return this._w?.objects ?? false; }
  get writableNeedDrain(): boolean { const w = this._w; return w !== null && !this.destroyed && !w.ending && w.needDrain; }
  get writableCorked(): number { return this._w?.corked ?? 0; }

  _write(chunk: any, encoding: string, callback: WriteCallback): void {
    if (this.#write === null) throw without("_write()");
    this.#write(chunk, encoding, callback);
  }
  _final(callback: WriteCallback): void {
    if (this.#final === null) this.#none = true;
    else this.#final(callback);
  }

  write(chunk: any, encoding?: any, callback?: Callback): boolean { return this.#put(chunk, encoding, callback); }
  #put(chunk: any, encoding?: any, callback?: Callback): boolean {
    const w = this._w!;
    const done: Callback = typeof encoding === "function" ? encoding as Callback : callback ?? (() => {});
    let named: string = typeof encoding === "string" ? encoding : w.encoding;
    if (chunk === null) throw new StreamError("ERR_STREAM_NULL_VALUES", "May not write null values to stream");
    let part: any = chunk;
    if (!w.objects) {
      if (typeof chunk !== "string") { part = bytesOf(chunk, undefined); named = "buffer"; }
      else if (w.decode) { part = bytesOf(chunk, named); named = "buffer"; }
    }
    const why = w.ending ? ended() : this.destroyed ? gone("write") : null;
    if (why !== null) {
      later(() => done(why));
      this._fail(why);
      return false;
    }
    w.pending++;
    const size = this.#size(part);
    w.length += size;
    const more = w.length < w.most;
    if (!more) w.needDrain = true;
    if (w.writing || w.corked > 0 || this.errored !== null) w.waiting.push(new Waiting(part, named, done));
    else this.#start(part, named, done);
    return more && this.errored === null && !this.destroyed;
  }
  #size(part: any): number { return this._w!.objects ? 1 : typeof part === "string" ? part.length : (part as Buffer).length; }
  #start(part: any, encoding: string, done: Callback): void {
    const w = this._w!;
    w.size = this.#size(part);
    w.done = done;
    w.writing = true;
    w.sync = true;
    if (this.destroyed) this.#wrote(gone("write"));
    else {
      let called = false;
      this._write(part, encoding, (e) => {
        if (called) { this._fail(new StreamError("ERR_MULTIPLE_CALLBACK", "Callback called multiple times")); return; }
        called = true;
        this.#wrote(e);
      });
    }
    w.sync = false;
  }
  #wrote(e: any): void {
    const w = this._w!;
    const sync = w.sync, done = w.done!;
    w.writing = false;
    w.done = null;
    w.length -= w.size;
    w.size = 0;
    if (e !== undefined && e !== null) {
      this.errored ??= e;
      const fails = (): void => {
        w.pending--;
        done(e);
        this._dropWaiting();
        this._fail(e);
      };
      if (sync) later(fails); else fails();
      return;
    }
    if (w.waiting.length > 0) this.#clear();
    if (sync) later(() => this.#after(done)); else this.#after(done);
  }
  #after(done: Callback): void {
    const w = this._w!;
    if (!w.ending && !this.destroyed && w.length === 0 && w.needDrain) {
      w.needDrain = false;
      this.emit("drain");
    }
    w.pending--;
    done(null);
    if (this.destroyed) this._dropWaiting();
    this.#finish(false);
  }
  #clear(): void {
    const w = this._w!;
    if (w.corked > 0 || w.clearing || this.destroyed) return;
    w.clearing = true;
    let at = 0;
    while (at < w.waiting.length && !w.writing) {
      const one = w.waiting[at++];
      this.#start(one.chunk, one.encoding, one.done);
    }
    w.waiting = w.waiting.slice(at);
    w.clearing = false;
  }
  cork(): void { this._w!.corked++; }
  uncork(): void {
    const w = this._w!;
    if (w.corked === 0) return;
    w.corked--;
    if (!w.writing) this.#clear();
  }
  setDefaultEncoding(encoding: string): this { this._w!.encoding = encoding; return this; }

  end(chunk?: any, encoding?: any, callback?: Callback): this {
    const w = this._w!;
    let part: any = chunk, done: Callback | undefined = callback;
    if (typeof chunk === "function") { done = chunk as Callback; part = undefined; }
    else if (typeof encoding === "function") done = encoding as Callback;
    let why: any = null;
    if (part !== undefined && part !== null) {
      if (w.ending) why = ended();
      this.#put(part, typeof encoding === "string" ? encoding : undefined);
    }
    if (w.corked > 0) { w.corked = 1; this.uncork(); }
    if (why === null) {
      if (this.errored === null && !w.ending) {
        w.ending = true;
        this.#finish(true);
        w.ended = true;
      } else if (w.finished) why = new StreamError("ERR_STREAM_ALREADY_FINISHED", "Cannot call end after a stream was finished");
      else if (this.destroyed) why = gone("end");
    }
    if (done !== undefined) {
      const f = done;
      if (why !== null) later(() => f(why));
      else if (w.finished) later(() => f());
      else w.onFinished.push(f);
    }
    return this;
  }
  #ready(): boolean {
    const w = this._w!;
    return w.ending && !this.destroyed && w.length === 0 && this.errored === null && w.waiting.length === 0 && !w.finished && !w.writing;
  }
  #finish(sync: boolean): void {
    const w = this._w!;
    if (!this.#ready()) return;
    if (!w.prefinished && !w.finalCalled) {
      w.finalCalled = true;
      this.#last();
    }
    if (w.pending !== 0 || !this.#ready()) return;
    w.pending++;
    if (sync) later(() => { if (this.#ready()) this.#finished(); else w.pending--; });
    else this.#finished();
  }
  #last(): void {
    const w = this._w!;
    let called = false;
    w.pending++;
    const done = (e?: any): void => {
      if (called) return;
      called = true;
      w.pending--;
      if (e !== undefined && e !== null) {
        const all = w.onFinished;
        w.onFinished = [];
        for (const f of all) f(e);
        this._fail(e);
      } else if (this.#ready()) {
        w.prefinished = true;
        this.emit("prefinish");
        w.pending++;
        later(() => this.#finished());
      }
    };
    try { this._final(done); } catch (e) { done(e); }
    if (this.#none) {
      called = true;
      w.pending--;
      w.prefinished = true;
      this.emit("prefinish");
    }
  }
  #finished(): void {
    const w = this._w!;
    w.pending--;
    w.finished = true;
    const all = w.onFinished;
    w.onFinished = [];
    for (const f of all) f(null);
    this.emit("finish");
    if (this._auto && (this._r === null || this._r.endEmitted)) this.destroy();
  }
}

export type DuplexOptions = Common & {
  allowHalfOpen?: boolean;
  readableObjectMode?: boolean; writableObjectMode?: boolean;
  readableHighWaterMark?: number; writableHighWaterMark?: number;
  encoding?: string; decodeStrings?: boolean; defaultEncoding?: string;
  read?(this: Duplex, size: number): void;
  write?(this: Duplex, chunk: any, encoding: string, callback: WriteCallback): void;
  final?(this: Duplex, callback: WriteCallback): void;
  destroy?(this: Duplex, error: Error | null, callback: WriteCallback): void;
};

export class Duplex extends Writable {
  constructor(options?: DuplexOptions) {
    super();
    this._r = new ReadState();
    if (options !== undefined) {
      this._both(options);
      const { read, write, final, destroy } = options;
      if (read !== undefined) this._reads((size) => read.call(this, size));
      if (write !== undefined) this._writes((chunk, encoding, callback) => write.call(this, chunk, encoding, callback));
      if (final !== undefined) this._ends((callback) => final.call(this, callback));
      if (destroy !== undefined) this._destroys((error, callback) => destroy.call(this, error, callback));
    }
  }
  _both(o: Common & { allowHalfOpen?: boolean; readableObjectMode?: boolean; writableObjectMode?: boolean; readableHighWaterMark?: number; writableHighWaterMark?: number; encoding?: string; decodeStrings?: boolean; defaultEncoding?: string }): void {
    this._common(o.emitClose, o.autoDestroy);
    this._readSide(o.objectMode === true || o.readableObjectMode === true, o.highWaterMark ?? o.readableHighWaterMark, o.encoding);
    this._writeSide(o.objectMode === true || o.writableObjectMode === true, o.highWaterMark ?? o.writableHighWaterMark, o.decodeStrings, o.defaultEncoding);
    this._halfOpen = o.allowHalfOpen ?? true;
  }
  get allowHalfOpen(): boolean { return this._halfOpen; }
  pipe<T>(to: T, options?: { end?: boolean }): T {
    this._pipes(to, options?.end ?? true);
    return to;
  }
}

export type TransformCallback = (error?: Error | null, data?: any) => void;

export type TransformOptions = Common & {
  allowHalfOpen?: boolean;
  readableObjectMode?: boolean; writableObjectMode?: boolean;
  readableHighWaterMark?: number; writableHighWaterMark?: number;
  encoding?: string; decodeStrings?: boolean; defaultEncoding?: string;
  transform?(this: Transform, chunk: any, encoding: string, callback: TransformCallback): void;
  flush?(this: Transform, callback: TransformCallback): void;
  final?(this: Transform, callback: WriteCallback): void;
  destroy?(this: Transform, error: Error | null, callback: WriteCallback): void;
};

export class Transform extends Duplex {
  #transform: ((chunk: any, encoding: string, callback: TransformCallback) => void) | null = null;
  #flush: ((callback: TransformCallback) => void) | null = null;
  #before: ((callback: WriteCallback) => void) | null = null;
  #waits: Callback | null = null;
  constructor(options?: TransformOptions) {
    super();
    this._r!.sync = false;
    if (options !== undefined) {
      this._both(options);
      const { transform, flush, final, destroy } = options;
      if (transform !== undefined) this.#transform = (chunk, encoding, callback) => transform.call(this, chunk, encoding, callback);
      if (flush !== undefined) this.#flush = (callback) => flush.call(this, callback);
      if (final !== undefined) this.#before = (callback) => final.call(this, callback);
      if (destroy !== undefined) this._destroys((error, callback) => destroy.call(this, error, callback));
    }
  }
  _transform(chunk: any, encoding: string, callback: TransformCallback): void {
    if (this.#transform === null) throw without("_transform()");
    this.#transform(chunk, encoding, callback);
  }
  _flush(callback: TransformCallback): void {
    if (this.#flush === null) callback();
    else this.#flush(callback);
  }
  _final(callback: WriteCallback): void {
    if (this.#before === null) this.#ending(callback);
    else this.#before((e) => { if (e !== undefined && e !== null) callback(e); else this.#ending(callback); });
  }
  #ending(callback: WriteCallback): void {
    if (this.destroyed) { callback(); return; }
    this._flush((e, data) => {
      if (e !== undefined && e !== null) { callback(e); return; }
      if (data !== undefined && data !== null) this.push(data);
      this.push(null);
      callback();
    });
  }
  _write(chunk: any, encoding: string, callback: WriteCallback): void {
    const r = this._r!, before = r.length;
    this._transform(chunk, encoding, (e, value) => {
      if (e !== undefined && e !== null) { callback(e); return; }
      if (value !== undefined && value !== null) this.push(value);
      if (r.ended || before === r.length || r.length < r.most) callback();
      else this.#waits = callback;
    });
  }
  _read(_size: number): void {
    const f = this.#waits;
    this.#waits = null;
    f?.();
  }
}

export class PassThrough extends Transform {
  _transform(chunk: any, _encoding: string, callback: TransformCallback): void { callback(null, chunk); }
}

// What `a.pipe(b)` listens to.
class Pipe {
  from: Readable;
  to: any;
  #ends: boolean;
  #drains: boolean = false;
  #off: (() => void)[] = [];
  constructor(from: Readable, to: any, ends: boolean) { this.from = from; this.to = to; this.#ends = ends; }
  #listen(of: Readable, name: string, f: (...args: any[]) => void, first: boolean = false): void {
    if (first) of.prependListener(name, f); else of.on(name, f);
    this.#off.push(() => { of.removeListener(name, f); });
  }
  start(): void {
    const { from, to } = this;
    if (!(to instanceof Writable)) {
      if (to instanceof Stream || (typeof to.on === "function" && to.fd === undefined)) {
        passes(from, to, this.#ends);
        return;
      }
      // `process.stdout`, which is written at once.
      this.#listen(from, "data", (part) => { to.write(part); });
      return;
    }
    const end = (): void => { if (this.#ends) to.end(); else from.unpipe(to); };
    if (from._r!.endEmitted) later(end); else this.#listen(from, "end", end);
    this.#listen(from, "data", (part) => { if (!to.write(part)) this.#wait(); });
    this.#listen(to, "error", (e) => {
      from.unpipe(to);
      if (to.listenerCount("error") === 0) { if (!to._errorSaid) to._fail(e); else to.emit("error", e); }
    }, true);
    this.#listen(to, "close", () => { from.unpipe(to); });
    this.#listen(to, "finish", () => { from.unpipe(to); });
    to.emit("pipe", from);
    if (to.writableNeedDrain) this.#wait();
    else if (from._r!.flowing !== true) from.resume();
  }
  #wait(): void {
    const { from, to } = this, r = from._r!;
    if (!r.waits.includes(to)) r.waits.push(to);
    from.pause();
    if (this.#drains) return;
    this.#drains = true;
    this.#listen(to as Writable, "drain", () => {
      r.waits = r.waits.filter((x) => x !== to);
      if (r.waits.length === 0 && from.listenerCount("data") > 0) from.resume();
    });
  }
  stop(): void {
    for (const f of this.#off) f();
    this.#off = [];
    if (this.to instanceof Writable) this.to.emit("unpipe", this.from);
  }
}

type FinishedOptions = { readable?: boolean; writable?: boolean; error?: boolean };

// Calls `f` when `of` has ended, failed or closed too early.
function finishes(of: Readable, options: FinishedOptions, f: Callback): () => void {
  const r = options.readable === false ? null : of._r, w = options.writable === false ? null : of._w;
  let called = false;
  const off: (() => void)[] = [];
  const done = (e?: any): void => {
    if (called) return;
    called = true;
    if (e === undefined || e === null) f(); else f(e);
  };
  const listen = (name: string, g: (...args: any[]) => void): void => { of.on(name, g); off.push(() => { of.removeListener(name, g); }); };
  let read = r === null || r.endEmitted, wrote = w === null || w.finished;
  // One that closes by itself says so last.
  const waits = of._auto && of._closes && (of._r === null || r !== null) && (of._w === null || w !== null);
  const check = (): void => { if (read && wrote && !waits) done(); };
  listen("end", () => { read = true; check(); });
  listen("finish", () => { wrote = true; check(); });
  if (options.error !== false) listen("error", (e) => done(e));
  const close = (): void => {
    if (of.errored !== null) done(of.errored);
    else if (!read || !wrote) done(early());
    else done();
  };
  listen("close", close);
  if (of._closeSaid) later(close);
  else if (read && wrote && (!waits || of.closed)) later(() => done());
  return () => { called = true; for (const g of off) g(); };
}

export function finished(of: any, options: any, f?: Callback): () => void {
  return typeof options === "function" ? finishes(of as Readable, {}, options as Callback) : finishes(of as Readable, options as FinishedOptions, f!);
}

function runs(parts: any[], f: (error?: any, value?: any) => void): any {
  let first: any = null, left = 0, over = false, value: any = undefined;
  const all: Readable[] = [];
  const settle = (): void => {
    if (over || left > 0) return;
    over = true;
    if (first !== null) f(first, undefined); else f(undefined, value);
  };
  const fails = (e: any): void => {
    if (e === undefined || e === null) return;
    if (first === null || (first as { code?: string }).code === "ERR_STREAM_PREMATURE_CLOSE") first = e;
    for (const s of all) s.destroy(e);
  };
  const watch = (s: Readable, reads: boolean, writes: boolean): void => {
    all.push(s);
    left++;
    finishes(s, { readable: reads, writable: writes }, (e?: any) => { left--; fails(e); settle(); });
    s.on("error", () => {});
  };
  let last: any = undefined;
  parts.forEach((p: any, i: number) => {
    const ends = i === parts.length - 1;
    if (typeof p === "function") {
      const got: any = i === 0 ? p() : p(last);
      if (ends && got instanceof Promise) {
        left++;
        got.then((v: any) => { value = v; left--; settle(); }, (e: any) => { left--; fails(e); settle(); });
        last = got;
        return;
      }
      last = Readable.from(got);
      watch(last as Readable, true, false);
      if (ends) (last as Readable).resume();
      return;
    }
    const s: Readable = p instanceof Readable ? p : ends && typeof p.write === "function" ? written(p) : Readable.from(p);
    if (i > 0) (last as Readable).pipe(s);
    watch(s, !ends, i > 0);
    last = s;
  });
  return last;
}

// `process.stdout`, which is written at once, as a stream.
const written = (to: any): Writable => new Writable({ write(chunk, _encoding, callback) { to.write(chunk); callback(); } });

const listed = (parts: any[]): any[] => parts.length === 1 && Array.isArray(parts[0]) ? parts[0] as any[] : parts;

export function pipeline(...parts: any[]): any {
  const f = parts[parts.length - 1] as Callback;
  return runs(listed(parts.slice(0, -1)), f);
}

export const promises = {
  pipeline: (...parts: any[]): Promise<any> => new Promise<any>((resolve, reject) => {
    // `{ signal }`
    runs(listed(parts), (e, value) => { if (e !== undefined && e !== null) reject(e); else resolve(value); });
  }),
  finished: (of: any, options?: FinishedOptions): Promise<void> => new Promise<void>((resolve, reject) => {
    finishes(of as Readable, options ?? {}, (e?: any) => { if (e !== undefined && e !== null) reject(e); else resolve(); });
  }),
};

export default Stream;
