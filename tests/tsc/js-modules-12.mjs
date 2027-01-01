// Modules of Node: channels for diagnostics, and the prototypes of streams.
import { channel, tracingChannel } from "node:diagnostics_channel";
import { AsyncLocalStorage } from "node:async_hooks";
import { Duplex, PassThrough, Readable, Writable } from "node:stream";
import Rs from "node:stream";
import { EventEmitter } from "node:events";
import { constants } from "node:os";
import os from "node:os";
import process from "node:process";
import { TextDecoder, TextEncoder } from "node:util";
{ const s = new AsyncLocalStorage(); const c = channel("x"); c.bindStore(s, (d) => ({ d })); c.runStores(5, () => console.log(s.getStore())); console.log(s.getStore(), c.hasSubscribers, c.unbindStore(s), c.hasSubscribers); const sym = Symbol("q"); channel(sym).subscribe((m, n) => console.log(m, n === sym)); channel(sym).publish("z"); }
{ const isR = (r) => r.pipe !== Rs.Writable.prototype.pipe; console.log(isR(new Rs.PassThrough()), isR({ pipe: 1 })); }
{ const isR = (r) => r.pipe !== Writable.prototype.pipe; console.log(isR(new Readable()), isR(new Writable())); }
{ const w = new Writable({ write(c, e, cb) { cb(); } }); w.on("error", (e) => console.log(e.code, e.message)); w.pipe(new PassThrough()); const d = new Duplex({ read() { this.push("a"); this.push(null); }, write(c, e, cb) { cb(); } }); d.pipe(new PassThrough()).on("data", (x) => console.log(String(x))); }
{ console.log(typeof Writable.prototype.write); }
{ console.log(typeof Writable.prototype.pipe); }
{ console.log(typeof EventEmitter.prototype.on, EventEmitter.prototype.zz); }
{ const w = new Writable(); const f = (r) => r.pipe === Writable.prototype.pipe; console.log(f(w), w.pipe === Writable.prototype.pipe, f(new Readable())); }
{ const f = (r) => r.pipe === Writable.prototype.pipe; console.log(f(new Writable())); }
{ console.log(constants.signals.SIGINT, os.constants.signals.SIGTERM, constants.priority.PRIORITY_LOW); }
{ const a = process.hrtime.bigint(); console.log(typeof a, a > 0n); }
{ console.log(new TextDecoder().decode(new TextEncoder().encode("xyz"))); }
