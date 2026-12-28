// What `process.stdin` and `fs.createReadStream` give: a file that is read in
// parts, each when it is asked for.
import { Readable } from "node:stream";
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

export class ReadStream extends Readable {
  fd: number;
  path: string;
  isTTY: boolean = false;
  bytesRead: number = 0;
  #over: boolean = false;
  #close: () => void;
  constructor(fd: number, path: string, close: () => void) {
    super();
    this.fd = fd;
    this.path = path;
    this.#close = close;
  }
  // The next part, or `null` at the end.
  part(): Buffer | null {
    if (this.#over || this.destroyed) return null;
    const got = readSome(this.fd, PART, this.path);
    if (got === null) this.#over = true;
    else this.bytesRead += got.length;
    return got;
  }
  _read(_size: number): void {
    __setImmediate(() => {
      if (this.destroyed) return;
      let part: Buffer | null = null;
      try { part = this.part(); } catch (e) { this.destroy(e); return; }
      this.push(part);
    });
  }
  _destroy(error: Error | null, callback: (error?: Error | null) => void): void {
    this.#close();
    __setImmediate(() => callback(error));
  }
}
