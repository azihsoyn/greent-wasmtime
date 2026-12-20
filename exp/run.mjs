// run.mjs WASM: nanoseconds a Sightglass program spends between bench.start and
// bench.end. The same small WASI (read-only files next to the program) is used
// on every JavaScript engine, so that only the engines differ.
import { readFileSync, existsSync } from "node:fs";
import { dirname, join } from "node:path";
const file = process.argv[2], dir = dirname(file);
let mem, a = 0n, b = 0n, text = "";
const dv = () => new DataView(mem.buffer), u8 = () => new Uint8Array(mem.buffer);
const OK = 0, BADF = 8, NOENT = 44, NOSYS = 52;
const fds = [{}, {}, {}, { dir: true }];
class Exit extends Error { constructor(c) { super(`exit ${c}`); this.code = c; } }
const iov = (p, n, f) => { let t = 0; for (let i = 0; i < n; i++) { const d = dv(), q = d.getUint32(p + 8 * i, true), l = d.getUint32(p + 8 * i + 4, true), k = f(q, l); t += k; if (k < l) break; } return t; };
const now = () => process.hrtime.bigint();
const impl = {
  args_sizes_get(c, s) { dv().setUint32(c, 0, true); dv().setUint32(s, 0, true); return OK; }, args_get: () => OK,
  environ_sizes_get(c, s) { dv().setUint32(c, 0, true); dv().setUint32(s, 0, true); return OK; }, environ_get: () => OK,
  clock_time_get(id, _p, out) { dv().setBigUint64(out, id === 0 ? BigInt(Date.now()) * 1000000n : now(), true); return OK; },
  clock_res_get(_i, out) { dv().setBigUint64(out, 1n, true); return OK; },
  random_get(p, n) { u8().fill(7, p, p + n); return OK; },
  sched_yield: () => OK, proc_exit(c) { throw new Exit(c); },
  fd_prestat_get(fd, out) { if (fd !== 3) return BADF; dv().setUint32(out, 0, true); dv().setUint32(out + 4, 1, true); return OK; },
  fd_prestat_dir_name(fd, p) { if (fd !== 3) return BADF; u8()[p] = 46; return OK; },
  fd_fdstat_get(fd, out) { if (!fds[fd]) return BADF; u8().fill(0, out, out + 24); u8()[out] = fds[fd].dir ? 3 : fds[fd].data ? 4 : 2; dv().setBigUint64(out + 8, ~0n & 0x1fffffffn, true); dv().setBigUint64(out + 16, 0x1fffffffn, true); return OK; },
  fd_fdstat_set_flags: () => OK,
  fd_filestat_get(fd, out) { const f = fds[fd]; if (!f) return BADF; u8().fill(0, out, out + 64); u8()[out + 16] = f.dir ? 3 : f.data ? 4 : 2; dv().setBigUint64(out + 32, BigInt(f.data?.length ?? 0), true); return OK; },
  path_open(fd, _df, p, n, _of, _rb, _ri, _ff, out) {
    if (fd !== 3) return BADF; const path = join(dir, new TextDecoder().decode(u8().slice(p, p + n))); if (!existsSync(path)) return NOENT;
    fds.push({ data: readFileSync(path), pos: 0 }); dv().setUint32(out, fds.length - 1, true); return OK; },
  fd_read(fd, p, n, out) { const f = fds[fd]; if (!f) return BADF; const t = iov(p, n, (q, l) => { if (!f.data) return 0; const s = f.data.subarray(f.pos, f.pos + l); u8().set(s, q); f.pos += s.length; return s.length; }); dv().setUint32(out, t, true); return OK; },
  fd_write(fd, p, n, out) { const t = iov(p, n, (q, l) => { if (fd === 2 && text.length < 400) text += new TextDecoder().decode(u8().slice(q, q + l)); return l; }); dv().setUint32(out, t, true); return OK; },
  fd_seek(fd, off, wh, out) { const f = fds[fd]; if (!f?.data) return 70; f.pos = Number(off) + (wh === 0 ? 0 : wh === 1 ? f.pos : f.data.length); dv().setBigUint64(out, BigInt(f.pos), true); return OK; },
  fd_tell(fd, out) { const f = fds[fd]; if (!f?.data) return 70; dv().setBigUint64(out, BigInt(f.pos), true); return OK; },
  fd_close(fd) { if (!fds[fd]) return BADF; fds[fd] = undefined; return OK; },
};
const m = new WebAssembly.Module(readFileSync(file)), imports = {};
for (const { module, name } of WebAssembly.Module.imports(m))
  (imports[module] ??= {})[name] = module === "bench" ? (name === "start" ? () => { a = now(); } : () => { b = now(); }) : impl[name] ?? (() => { text += `[${name}]`; return NOSYS; });
const i = new WebAssembly.Instance(m, imports); mem = i.exports.memory;
let err = "";
try { i.exports._start(); } catch (e) { if (!(e instanceof Exit && e.code === 0)) err = String(e).split("\n")[0]; }
console.log(b > a && !err ? `${b - a}` : `0 ${err} ${text}`.replaceAll("\n", " "));
