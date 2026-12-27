// What `node:fs` has for streams (`streams` in `modules.rs`).
import { __openToRead } from "node:fs";
import { ReadStream } from "greent:streams";

type Encoding = { encoding?: string | null; start?: number; end?: number };

export { ReadStream };
export function createReadStream(path: string, options?: string | Encoding | null): ReadStream {
  const e = options === null || options === undefined ? null : typeof options === "string" ? options : options.encoding ?? null;
  if (options !== null && typeof options === "object" && (options.start !== undefined || options.end !== undefined)) throw new Error("fs.createReadStream: the options start and end are not supported yet");
  __enter();
  try {
    const fd = __openToRead(path);
    const out = new ReadStream(fd, path, () => { __wasi_fd_close(fd); });
    return e === null ? out : out.setEncoding(e);
  } finally {
    __leave();
  }
}
