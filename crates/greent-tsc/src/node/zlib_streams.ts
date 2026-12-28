// `node:zlib` for programs that also use its streams (`STREAMS` in `modules.rs`).
import { Transform, type TransformCallback } from "node:stream";
import { __packed, __unpacked, type ZlibOptions } from "greent:zlib";
export * from "greent:zlib";

// All of the input is kept until its end.
class Zlib extends Transform {
  bytesWritten: number = 0;
  #parts: Buffer[] = [];
  #work: (b: Buffer) => Buffer;
  constructor(work: (b: Buffer) => Buffer) { super(); this.#work = work; }
  _transform(chunk: any, encoding: BufferEncoding, done: TransformCallback): void {
    const b: Buffer = typeof chunk === "string" ? Buffer.from(chunk, encoding) : Buffer.from(chunk as Uint8Array);
    this.bytesWritten += b.length;
    this.#parts.push(b);
    done();
  }
  _flush(done: TransformCallback): void {
    let out = Buffer.alloc(0);
    try { out = this.#work(Buffer.concat(this.#parts)); } catch (e) { done(e as Error); return; }
    for (let i = 0; i < out.length; i += 16384) this.push(out.subarray(i, i + 16384));
    done();
  }
}
export function createGzip(options?: ZlibOptions): Zlib { return new Zlib((b) => __packed(b, 1, options)); }
export function createDeflate(options?: ZlibOptions): Zlib { return new Zlib((b) => __packed(b, 2, options)); }
export function createDeflateRaw(options?: ZlibOptions): Zlib { return new Zlib((b) => __packed(b, 0, options)); }
export function createGunzip(options?: ZlibOptions): Zlib { return new Zlib((b) => __unpacked(b, 1)); }
export function createInflate(options?: ZlibOptions): Zlib { return new Zlib((b) => __unpacked(b, 2)); }
export function createInflateRaw(options?: ZlibOptions): Zlib { return new Zlib((b) => __unpacked(b, 0)); }
export function createUnzip(options?: ZlibOptions): Zlib { return new Zlib((b) => __unpacked(b, 3)); }
