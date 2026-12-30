const go = async () => { const m = await import("./js-dynamic/b.mjs"); console.log(m.x, m.f(2), m.default, Object.keys(m).join()); m.inc(); return m; };
await go(); const again = await import("./js-dynamic/b.mjs"); console.log(typeof again.inc, again.count);
await import("./js-dynamic/c.cjs").then((c) => console.log(c.default.k, Object.keys(c).includes("default")));
try { await import("./js-dynamic/nope.mjs"); } catch (e) { console.log(e.code, e instanceof Error); }
try { await import("no-such-pkg"); } catch (e) { console.log(e.code, e.message.startsWith("Cannot find package 'no-such-pkg'")); }
const { join } = await import("node:path"); console.log(join("a", "b")); const p = await import("node:path"); console.log(p.default.join("x", "y"));
if (globalThis.zork) await import("./js-dynamic/never.mjs"); const q = await import("./js-dynamic/quiet.mjs"); console.log(q.one, new q.K().v);
import { fileURLToPath } from "node:url"; import path from "node:path";
console.log(import.meta.main, import.meta.env, import.meta.env?.MODE, import.meta.url === new URL("./js-dynamic.mjs", import.meta.url).href);
console.log(path.basename(fileURLToPath(import.meta.url)), path.basename(import.meta.dirname), path.basename(import.meta.filename));
if (process.argv[1] === fileURLToPath(import.meta.url)) console.log("started by itself");
