class Res {
  name: string; constructor(name: string) { this.name = name; console.log("open " + name); }
  [Symbol.dispose](): void { console.log("close " + this.name); }
}
function f(n: number): string {
  using a = new Res("a"), b = new Res("b");
  if (n === 0) return "early " + a.name;
  using c = n > 1 ? new Res("c") : null;
  if (n === 3) throw new Error("bad");
  return "end " + b.name + (c?.name ?? "-");
}
for (const n of [0, 1, 2, 3]) { try { console.log(f(n)); } catch (e) { console.log((e as Error).message); } }
class Conn { [Symbol.asyncDispose](): Promise<void> { return Promise.resolve().then(() => { console.log("bye"); }); } id = 1; }
async function g() { await using c = new Conn(); for (let i = 0; i < 2; i++) { using r = new Res("r" + i); if (i === 1) break; } return c.id; }
g().then((x) => console.log(x));
interface Lock extends Disposable { held: boolean }
const lock = (): Lock => { const l = { held: true, [Symbol.dispose]() { l.held = false; } }; return l; };
const l = lock(); { using k = l; console.log(k.held); } console.log(l.held);
class R1 implements Disposable { [Symbol.dispose]() { console.log("r1"); } }
const make = (): Disposable => new R1();
function f2() { using a = make(); console.log("in"); }
f2();
