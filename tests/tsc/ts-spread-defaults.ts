type Plugin = { name: string; run(x: number): string; opts?: { v: number } };
const defaults: Plugin = { name: "d", run(x) { return `${this.name}:${x}:${this.opts?.v ?? "-"}`; } };
const make = (p: Partial<Plugin>): Plugin => ({ ...defaults, ...p }); const ps = [make({ name: "a" }), make({ opts: { v: 3 } }), make({ name: "z", run: (x) => "arrow" + x })];
console.log(ps.map((p) => p.run(1)).join(" ")); const again = { ...ps[0], name: "again" }; console.log(again.run(2), ps[0].run(2));
let state = { count: 0, label() { return "c" + this.count; } }; for (let i = 0; i < 3; i++) state = { ...state, count: state.count + 1 }; console.log(state.label(), state.count);
