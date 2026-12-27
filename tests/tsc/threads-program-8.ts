// A bank with a lock per account, a read-write lock and a semaphore.
import { go, Mutex, Channel } from "greent:threads";
class Semaphore { private readonly slots: Channel<null>; constructor(n: number) { this.slots = new Channel<null>(n); } async use<T>(f: () => Promise<T> | T): Promise<T> { await this.slots.send(null); try { return await f(); } finally { await this.slots.recv(); } } }
class Account { readonly lock = new Mutex(); readonly id: number; balance: number; constructor(id: number, balance: number) { this.id = id; this.balance = balance; } }
class Insufficient extends Error { readonly need: number; readonly have: number; constructor(need: number, have: number) { super(`need ${need}, have ${have}`); this.need = need; this.have = have; this.name = "Insufficient"; } }
const accounts = Array.from({ length: 8 }, (_, i) => new Account(i, 1000));
const transfer = (a: Account, b: Account, n: number): void => { if (a === b) return; const [first, second] = a.id < b.id ? [a, b] : [b, a]; first.lock.run(() => second.lock.run(() => { if (a.balance < n) throw new Insufficient(n, a.balance); a.balance -= n; b.balance += n; })); };
const sem = new Semaphore(3); let failed = 0; const m = new Mutex();
await Promise.all(Array.from({ length: 40 }, (_, t) => sem.use(() => go(() => { for (let i = 0; i < 50; i++) { try { transfer(accounts[(t + i) % 8], accounts[(t * 3 + i * 5) % 8], (i % 7) + 1); } catch (e) { if (e instanceof Insufficient) m.run(() => { failed++; }); else throw e; } } }))));
console.log(accounts.reduce((s, a) => s + a.balance, 0), failed, accounts.every((a) => a.balance >= 0));
try { transfer(accounts[0], accounts[1], 1e6); } catch (e) { console.log(e instanceof Insufficient && e.name, e instanceof Insufficient ? e.need : 0); }
const stats: Record<string, { n: number; sum: number }> = {}; await Promise.all(["a", "b", "a", "c", "b", "a"].map((k, i) => go(() => m.run(() => { const s = (stats[k] ??= { n: 0, sum: 0 }); s.n++; s.sum += i; })))); console.log(Object.entries(stats).sort(([a], [b]) => a.localeCompare(b)).map(([k, { n, sum }]) => `${k}:${n}:${sum}`).join(" "));
