// threads.mjs WASM ARGS...: runs a wasi-threads program on a JavaScript engine, one Worker per thread.
// Workers are kept and used again, and PRELOAD of them are started before the program, so that a
// thread costs a wake-up and a new instance, not the start of a Worker, as long as one is free.
import { readFileSync, writeSync } from "node:fs";
import { Worker, isMainThread, workerData } from "node:worker_threads";
import { fileURLToPath } from "node:url";
const OK = 0, NOSYS = 52, IDLE = 0, BUSY = 1, START = 2;
class Exit extends Error { constructor(c) { super(`exit ${c}`); this.code = c; } }

function imports(module, memory, args, spawn) {
  const dv = () => new DataView(memory.buffer), u8 = () => new Uint8Array(memory.buffer);
  const strings = args.map((a) => new TextEncoder().encode(a + "\0"));
  const wasi = {
    args_sizes_get(c, s) { dv().setUint32(c, strings.length, true); dv().setUint32(s, strings.reduce((n, a) => n + a.length, 0), true); return OK; },
    args_get(v, p) { for (const a of strings) { dv().setUint32(v, p, true); u8().set(a, p); v += 4; p += a.length; } return OK; },
    clock_time_get(id, _p, out) { dv().setBigUint64(out, id === 0 ? BigInt(Date.now()) * 1000000n : process.hrtime.bigint(), true); return OK; },
    fd_write(fd, p, n, out) {
      let t = 0; const d = dv();
      for (let i = 0; i < n; i++) { const q = d.getUint32(p + 8 * i, true), l = d.getUint32(p + 8 * i + 4, true); t += l ? writeSync(fd, Buffer.from(u8().slice(q, q + l))) : 0; }
      d.setUint32(out, t, true); return OK; },
    fd_fdstat_get(_fd, out) { u8().fill(0, out, out + 24); u8()[out] = 2; dv().setBigUint64(out + 8, 0x1fffffffn, true); return OK; },
    sched_yield: () => OK, fd_close: () => OK, fd_seek: () => 70, proc_exit(c) { throw new Exit(c); },
  };
  const o = { env: { memory }, wasi: { "thread-spawn": spawn } };
  for (const { module: m, name } of WebAssembly.Module.imports(module)) if (m === "wasi_snapshot_preview1") (o[m] ??= {})[name] = wasi[name] ?? (() => NOSYS);
  return o;
}

if (isMainThread) {
  const [file, ...args] = process.argv.slice(2);
  const module = new WebAssembly.Module(readFileSync(file));
  const memory = new WebAssembly.Memory({ initial: +(process.env.PAGES ?? 2), maximum: 16384, shared: true });
  const workers = [];
  let next = 0, tid = 0;
  const add = (state) => {
    const job = new Int32Array(new SharedArrayBuffer(16));
    job[0] = state;
    const w = new Worker(fileURLToPath(import.meta.url), { workerData: { module, memory, job, args } });
    w.on("error", (e) => { console.error("worker: " + e); process.exit(1); });
    workers.push(job);
    return job;
  };
  const spawn = (arg) => {
    let job;
    for (let i = 0; i < workers.length; i++) {
      const j = workers[(next + i) % workers.length];
      if (Atomics.load(j, 0) === IDLE) { job = j; next = (next + i + 1) % workers.length; break; }
    }
    job ??= add(BUSY);
    job[1] = ++tid; job[2] = arg;
    Atomics.store(job, 0, START); Atomics.notify(job, 0);
    return tid;
  };
  for (let i = 0; i < +(process.env.PRELOAD ?? 0); i++) add(BUSY);
  for (const j of workers) Atomics.wait(j, 0, BUSY);
  let code = 0;
  try { new WebAssembly.Instance(module, imports(module, memory, ["bench", ...args], spawn)).exports._start(); }
  catch (e) { if (!(e instanceof Exit)) console.error(String(e)); code = e.code ?? 1; }
  if (process.env.SHOW) console.error(`workers ${workers.length} threads ${tid}`);
  process.exit(code);
} else {
  const { module, memory, job, args } = workerData;
  Atomics.compareExchange(job, 0, BUSY, IDLE); Atomics.notify(job, 0);
  for (;;) {
    let s;
    while ((s = Atomics.load(job, 0)) !== START) Atomics.wait(job, 0, s);
    Atomics.store(job, 0, BUSY);
    const i = new WebAssembly.Instance(module, imports(module, memory, args, () => -1));
    i.exports.wasi_thread_start(job[1], job[2]);
    Atomics.store(job, 0, IDLE);
  }
}
