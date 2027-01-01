// `node:zlib` for programs that also use its streams (`STREAMS` in `modules.rs`).
import { Transform, type TransformCallback } from "node:stream";
import { __packed, __unpacked, type ZlibOptions } from "greent:zlib";
export * from "greent:zlib";

type Work = (b: Buffer) => Buffer;

// What `zlib` has under its streams, for packages that call it themselves: the
// output is made at once from all of the input, and then given in parts.
class Handle {
  #work: Work;
  #state: Uint32Array;
  #failed: (e: Error) => void;
  #out: Buffer | null = null;
  #at: number = 0;
  constructor(work: Work, state: Uint32Array, failed: (e: Error) => void) { this.#work = work; this.#state = state; this.#failed = failed; }
  writeSync(flush: number, from: Uint8Array | null, start: number, size: number, to: Uint8Array, at: number, room: number): void {
    if (this.#out === null) {
      try { this.#out = this.#work(from === null ? Buffer.alloc(0) : Buffer.from(from.subarray(start, start + size))); }
      catch (e) { this.#failed(e as Error); return; }
    }
    const n = Math.min(room, this.#out.length - this.#at);
    to.set(this.#out.subarray(this.#at, this.#at + n), at);
    this.#at += n;
    this.#state[0] = room - n;
    this.#state[1] = 0;
  }
  close(): void {}
  reset(): void { this.#out = null; this.#at = 0; }
}

// All of the input is kept until its end.
class Zlib extends Transform {
  bytesWritten: number = 0;
  _writeState: Uint32Array = new Uint32Array(2);
  _handle: Handle | null;
  _hadError: boolean = false;
  _chunkSize: number;
  _outBuffer: Buffer;
  _outOffset: number = 0;
  _finishFlushFlag: number = 4;
  #parts: Buffer[] = [];
  #work: Work;
  constructor(options: ZlibOptions | undefined, work: Work) {
    super();
    this.#work = work;
    this._chunkSize = options?.chunkSize ?? 16384;
    this._outBuffer = Buffer.alloc(this._chunkSize);
    this._handle = new Handle(work, this._writeState, (e) => { this._hadError = true; this.emit("error", e); });
  }
  _transform(chunk: any, encoding: BufferEncoding, done: TransformCallback): void {
    const b: Buffer = typeof chunk === "string" ? Buffer.from(chunk, encoding) : Buffer.from(chunk as Uint8Array);
    this.bytesWritten += b.length;
    this.#parts.push(b);
    // Never before the code that writes has ended.
    __setImmediate(() => { done(); });
  }
  _flush(done: TransformCallback): void {
    __setImmediate(() => {
      let out = Buffer.alloc(0);
      try { out = this.#work(Buffer.concat(this.#parts)); } catch (e) { done(e as Error); return; }
      for (let i = 0; i < out.length; i += this._chunkSize) this.push(out.subarray(i, i + this._chunkSize));
      done();
    });
  }
}
export class Gzip extends Zlib { constructor(options?: ZlibOptions) { super(options, (b) => __packed(b, 1, options)); } }
export function createGzip(options?: ZlibOptions): Gzip { return new Gzip(options); }
export class Deflate extends Zlib { constructor(options?: ZlibOptions) { super(options, (b) => __packed(b, 2, options)); } }
export function createDeflate(options?: ZlibOptions): Deflate { return new Deflate(options); }
export class DeflateRaw extends Zlib { constructor(options?: ZlibOptions) { super(options, (b) => __packed(b, 0, options)); } }
export function createDeflateRaw(options?: ZlibOptions): DeflateRaw { return new DeflateRaw(options); }
export class Gunzip extends Zlib { constructor(options?: ZlibOptions) { super(options, (b) => __unpacked(b, 1)); } }
export function createGunzip(options?: ZlibOptions): Gunzip { return new Gunzip(options); }
export class Inflate extends Zlib { constructor(options?: ZlibOptions) { super(options, (b) => __unpacked(b, 2)); } }
export function createInflate(options?: ZlibOptions): Inflate { return new Inflate(options); }
export class InflateRaw extends Zlib { constructor(options?: ZlibOptions) { super(options, (b) => __unpacked(b, 0)); } }
export function createInflateRaw(options?: ZlibOptions): InflateRaw { return new InflateRaw(options); }
export class Unzip extends Zlib { constructor(options?: ZlibOptions) { super(options, (b) => __unpacked(b, 3)); } }
export function createUnzip(options?: ZlibOptions): Unzip { return new Unzip(options); }
