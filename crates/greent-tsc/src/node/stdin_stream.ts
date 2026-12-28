// `greent:streams` for programs that only read `process.stdin` line by line or
// part by part (`STREAMS` in `modules.rs`): much less code than `node:stream`.
import { EventEmitter } from "node:events";
import { SystemError, taken } from "greent:sys";

const BASE = 65536, PART = 65536;

// At most the next `most` bytes of an open file, or `null` at its end.
function readSome(fd: number, most: number, path: string): Buffer | null {
  __enter();
  try {
    __room(16 + most);
    __store32(BASE, BASE + 16);
    __store32(BASE + 4, most);
    const e = __wasi_fd_read(fd, BASE, 1, BASE + 8);
    if (e !== 0) throw new SystemError(e, "read", path);
    const got = __load32(BASE + 8);
    return got === 0 ? null : __buffer(taken(BASE + 16, got), got);
  } finally {
    __leave();
  }
}

export class ReadStream extends EventEmitter {
  fd: number;
  path: string;
  isTTY: boolean = false;
  bytesRead: number = 0;
  readableEnded: boolean = false;
  destroyed: boolean = false;
  #text: boolean = false;
  // The start of a character whose other bytes are in the next part.
  #begun: Buffer = Buffer.alloc(0);
  #flows: boolean = false;
  #paused: boolean = false;
  #close: () => void;
  constructor(fd: number, path: string, close: () => void) {
    super();
    this.fd = fd;
    this.path = path;
    this.#close = close;
  }
  // The next part, or `null` at the end.
  part(): Buffer | null {
    if (this.readableEnded || this.destroyed) return null;
    const got = readSome(this.fd, PART, this.path);
    if (got === null) this.readableEnded = true;
    else this.bytesRead += got.length;
    return got;
  }
  #shown(part: Buffer): string | Buffer {
    if (!this.#text) return part;
    const all = this.#begun.length === 0 ? part : Buffer.concat([this.#begun, part]);
    let end = all.length, at = end - 1;
    while (at >= 0 && end - at < 4 && (all[at] & 0xc0) === 0x80) at--;
    if (at >= 0 && all[at] >= 0xc0 && end - at < (all[at] >= 0xf0 ? 4 : all[at] >= 0xe0 ? 3 : 2)) end = at;
    this.#begun = all.subarray(end);
    return all.toString("utf8", 0, end);
  }
  setEncoding(encoding: string): this {
    if (encoding !== "utf8" && encoding !== "utf-8") throw new TypeError("the encoding '" + encoding + "' is not supported yet");
    this.#text = true;
    return this;
  }
  on(name: string, f: (...args: any[]) => any): this {
    super.on(name, f);
    if (name === "data") this.resume();
    return this;
  }
  resume(): this {
    this.#paused = false;
    if (!this.#flows) { this.#flows = true; __setImmediate(() => this.#flow()); }
    return this;
  }
  pause(): this { this.#paused = true; return this; }
  isPaused(): boolean { return this.#paused; }
  #flow(): void {
    this.#flows = false;
    if (this.#paused || this.destroyed) return;
    let part: Buffer | null = null;
    try { part = this.part(); } catch (e) {
      this.destroy();
      this.emit("error", e);
      return;
    }
    if (part === null) {
      this.emit("end");
      this.destroy();
      return;
    }
    this.emit("data", this.#shown(part));
    this.#flows = true;
    __setImmediate(() => this.#flow());
  }
  destroy(): this {
    if (this.destroyed) return this;
    this.destroyed = true;
    this.#close();
    __setImmediate(() => { this.emit("close"); });
    return this;
  }
  async *[Symbol.asyncIterator](): AsyncGenerator<any, void, unknown> {
    try {
      for (let part = this.part(); part !== null; part = this.part()) yield this.#shown(part);
    } finally {
      this.destroy();
    }
  }
}
