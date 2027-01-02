// What `node:fs` has for streams (`streams` in `modules.rs`).
import { openSync, closeSync, readSync, writeSync } from "node:fs";
import { Readable, Writable } from "node:stream";

type Common = { encoding?: string | null; flags?: string | number; mode?: number; fd?: number | null; start?: number; autoClose?: boolean; emitClose?: boolean; highWaterMark?: number };
type Reading = Common & { end?: number };
type Done = (error?: Error | null) => void;

function shown(v: any): string {
  if (v === null || v === undefined) return String(v);
  if (typeof v === "string") return "type string ('" + v + "')";
  return typeof v === "object" ? "an instance of " + v.constructor.name : "type " + typeof v + " (" + String(v) + ")";
}
function whole(v: any, name: string): void {
  if (typeof v !== "number") throw new __TypeCode("The \"" + name + "\" argument must be of type number. Received " + shown(v));
  if (v === Infinity && name === "end") return;
  if (!Number.isInteger(v)) throw new __RangeCode("The value of \"" + name + "\" is out of range. It must be an integer. Received " + v);
  if (v < 0 || v > Number.MAX_SAFE_INTEGER) throw new __RangeCode("The value of \"" + name + "\" is out of range. It must be >= 0 && <= 9007199254740991. Received " + v);
}
function given(options: any): any {
  if (options === null || options === undefined) return {};
  return typeof options === "string" ? { encoding: options } : options;
}
function pathOf(path: any, fd: any): any {
  if (typeof path === "string" || (fd !== null && fd !== undefined)) return path;
  if (path instanceof Uint8Array) return Buffer.from(path).toString();
  if (path instanceof URL) return decodeURIComponent(path.pathname);
  throw new __TypeCode("The \"path\" argument must be of type string or an instance of Buffer or URL. Received " + shown(path));
}

// The open file of a stream. What the stream does before the file is open
// waits for that.
class Opened {
  fd: number | null;
  #ready: boolean;
  #waiting: (() => void)[] = [];
  constructor(stream: any, path: any, flags: string | number, fd: number | null | undefined) {
    this.fd = fd ?? null;
    this.#ready = this.fd !== null;
    if (this.#ready) return;
    __setImmediate(() => {
      let error: any = null;
      try { this.now(path, flags); } catch (e) { error = e; }
      this.#ready = true;
      if (error !== null) {
        this.#waiting = this.#waiting.slice(0, 0);
        stream.destroy(error);
        return;
      }
      const all = this.#waiting;
      this.#waiting = [];
      for (const f of all) f();
      stream.emit("open", this.fd);
      stream.emit("ready");
    });
  }
  // Opens the file at once, for those who cannot wait.
  now(path: any, flags: string | number): number | null {
    if (!this.#ready && this.fd === null) this.fd = openSync(path, flags);
    return this.fd;
  }
  when(f: () => void): void { if (this.#ready) f(); else this.#waiting.push(f); }
  close(error: Error | null, done: Done): void {
    this.when(() => {
      const fd = this.fd;
      this.fd = null;
      let failed: any = error;
      if (fd !== null) try { closeSync(fd); } catch (e) { failed = failed ?? e; }
      if (fd === null) done(failed); else __setImmediate(() => done(failed));
    });
  }
}

export class ReadStream extends Readable {
  path: any;
  flags: string | number;
  mode: number;
  start: number | undefined;
  end: number;
  pos: number | undefined;
  bytesRead: number = 0;
  #file: Opened;
  constructor(path: any, options?: string | Reading | null) {
    const o = given(options);
    super({ highWaterMark: o.highWaterMark ?? 65536, autoDestroy: o.autoClose ?? true, emitClose: o.emitClose ?? true });
    this.flags = o.flags ?? "r";
    this.mode = o.mode ?? 438;
    this.start = o.start;
    this.end = o.end ?? Infinity;
    this.pos = undefined;
    if (o.start !== undefined) {
      whole(o.start, "start");
      this.pos = o.start;
    }
    if (o.end !== undefined && o.end !== Infinity) {
      whole(o.end, "end");
      if (o.start !== undefined && o.start > o.end) throw new __RangeCode("The value of \"start\" is out of range. It must be <= \"end\" (here: " + o.end + "). Received " + o.start);
    }
    this.path = pathOf(path, o.fd);
    this.#file = new Opened(this, this.path, this.flags, o.fd);
    if (o.encoding) this.setEncoding(o.encoding);
  }
  get fd(): number | null { return this.#file.fd; }
  get pending(): boolean { return this.#file.fd === null; }
  _read(size: number): void {
    this.#file.when(() => {
      const pos = this.pos, most = Math.min(this.end - (pos ?? this.bytesRead) + 1, size);
      __setImmediate(() => {
        const fd = this.#file.fd;
        if (this.destroyed || fd === null) return;
        if (most <= 0) { this.push(null); return; }
        const part = Buffer.alloc(most);
        let n = 0;
        try { n = readSync(fd, part, 0, most, pos ?? null); } catch (e) { this.destroy(e as Error); return; }
        if (n === 0) { this.push(null); return; }
        this.bytesRead += n;
        if (pos !== undefined) this.pos = pos + n;
        this.push(n === most ? part : part.subarray(0, n));
      });
    });
  }
  // The next part, or `null` at the end, for `node:readline`.
  part(): Buffer | null {
    if (this.destroyed) return null;
    const fd = this.#file.now(this.path, this.flags), pos = this.pos;
    const most = Math.min(this.end - (pos ?? this.bytesRead) + 1, 65536);
    if (fd === null || most <= 0) return null;
    const part = Buffer.alloc(most), n = readSync(fd, part, 0, most, pos ?? null);
    if (n === 0) return null;
    this.bytesRead += n;
    if (pos !== undefined) this.pos = pos + n;
    return part.subarray(0, n);
  }
  _destroy(error: Error | null, callback: Done): void { this.#file.close(error, callback); }
  close(done?: Done): void {
    if (done !== undefined) this.once("close", () => done());
    this.destroy();
  }
}
export function createReadStream(path: any, options?: string | Reading | null): ReadStream { return new ReadStream(path, options); }

export class WriteStream extends Writable {
  path: any;
  flags: string | number;
  mode: number;
  start: number | undefined;
  pos: number | undefined;
  bytesWritten: number = 0;
  #file: Opened;
  #closes: boolean;
  constructor(path: any, options?: string | Common | null) {
    const o = given(options);
    super({ highWaterMark: o.highWaterMark ?? 65536, autoDestroy: o.autoClose ?? true, emitClose: o.emitClose ?? true });
    this.#closes = o.autoClose ?? true;
    this.flags = o.flags ?? "w";
    this.mode = o.mode ?? 438;
    this.start = o.start;
    this.pos = undefined;
    if (o.start !== undefined) {
      whole(o.start, "start");
      this.pos = o.start;
    }
    this.path = pathOf(path, o.fd);
    this.#file = new Opened(this, this.path, this.flags, o.fd);
    if (o.encoding) this.setDefaultEncoding(o.encoding);
  }
  get fd(): number | null { return this.#file.fd; }
  get pending(): boolean { return this.#file.fd === null; }
  _write(chunk: any, _encoding: string, callback: Done): void {
    const part = chunk as Buffer;
    this.#file.when(() => {
      const pos = this.pos;
      if (pos !== undefined) this.pos = pos + part.length;
      __setImmediate(() => {
        const fd = this.#file.fd;
        if (fd === null) { callback(); return; }
        let at = 0;
        try {
          while (at < part.length) at += writeSync(fd, part, at, part.length - at, pos === undefined ? null : pos + at);
        } catch (e) { callback(e as Error); return; }
        this.bytesWritten += part.length;
        callback();
      });
    });
  }
  // The file is made before the end, even if nothing is written.
  _final(callback: Done): void { this.#file.when(() => callback()); }
  _destroy(error: Error | null, callback: Done): void { this.#file.close(error, callback); }
  close(done?: Done): void {
    if (done !== undefined) {
      if (this.closed) { process.nextTick(done); return; }
      this.on("close", () => done());
    }
    if (!this.#closes) this.on("finish", () => { this.destroy(); });
    this.end();
  }
  destroySoon(): void { this.end(); }
}
export function createWriteStream(path: any, options?: string | Common | null): WriteStream { return new WriteStream(path, options); }
