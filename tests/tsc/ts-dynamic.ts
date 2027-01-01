const go = async () => { const m = await import("./js-dynamic/b.ts"); console.log(m.x, m.f(2), m.default, Object.keys(m).join()); m.inc(); return m; };
await go(); const again = await import("./js-dynamic/b.ts"); console.log(typeof again.inc, again.count);
const { join } = await import("node:path"); console.log(join("a", "b")); const p = await import("node:path"); console.log(p.default.join("x", "y"));
if ((globalThis as any).zork) await import("./js-dynamic/never.ts"); const q = await import("./js-dynamic/quiet.ts"); console.log(q.one, new q.K().v);
export {};
