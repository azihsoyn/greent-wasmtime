// What `node:fs` has for streams (`streams` in `modules.rs`).
import { __openToRead, __openToWrite } from "node:fs";
import { Writable } from "node:stream";
import { ReadStream } from "greent:streams";
import { writeAll } from "greent:sys";

type Encoding = { encoding?: string | null; start?: number; end?: number; highWaterMark?: number };
type Written = { encoding?: string | null; flags?: string; highWaterMark?: number };

// Opens a file, or gives the error for the stream to emit.
function opened(open: () => number): { fd: number; error: any } {
  __enter();
  try { return { fd: open(), error: null }; } catch (e) { return { fd: -1, error: e }; } finally { __leave(); }
}

export { ReadStream };
export function createReadStream(path: string, options?: string | Encoding | null): ReadStream {
  const e = options === null || options === undefined ? null : typeof options === "string" ? options : options.encoding ?? null;
  if (options !== null && typeof options === "object" && (options.start !== undefined || options.end !== undefined)) throw new Error("fs.createReadStream: the options start and end are not supported yet");
  const { fd, error } = opened(() => __openToRead(path));
  const out = new ReadStream(fd, path, () => { if (fd >= 0) __wasi_fd_close(fd); });
  if (error !== null) out.destroy(error);
  else __setImmediate(() => { out.emit("open", fd); out.emit("ready"); });
  return e === null ? out : out.setEncoding(e);
}

export class WriteStream extends Writable {
  fd: number;
  path: string;
  bytesWritten: number = 0;
  constructor(fd: number, path: string, most: number | undefined) {
    super({ highWaterMark: most });
    this.fd = fd;
    this.path = path;
  }
  _write(chunk: any, _encoding: string, callback: (error?: Error | null) => void): void {
    const part = chunk as Buffer;
    __setImmediate(() => {
      try { writeAll(this.fd, __raw(part), part.length, this.path); } catch (e) { callback(e as Error); return; }
      this.bytesWritten += part.length;
      callback();
    });
  }
  _destroy(error: Error | null, callback: (error?: Error | null) => void): void {
    if (this.fd >= 0) __wasi_fd_close(this.fd);
    __setImmediate(() => callback(error));
  }
}
export function createWriteStream(path: string, options?: string | Written | null): WriteStream {
  const given = options === null || options === undefined || typeof options === "string" ? undefined : options;
  const flags = given?.flags ?? "w";
  if (flags !== "w" && flags !== "a" && flags !== "wx") throw new Error("fs.createWriteStream: the flags '" + flags + "' are not supported yet");
  const { fd, error } = opened(() => __openToWrite(path, flags));
  const out = new WriteStream(fd, path, given?.highWaterMark);
  if (error !== null) out.destroy(error);
  else __setImmediate(() => { out.emit("open", fd); out.emit("ready"); });
  return out;
}
