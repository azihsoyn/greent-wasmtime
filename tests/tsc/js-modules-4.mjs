// Modules made of what `createRequire` gives, `promises` of `node:fs`, and
// small programs with async functions.
import { createRequire } from "node:module";
import { promises } from "node:fs";
const require = createRequire(import.meta.url);
const data = require("./js-forms/data.json");
console.log(data.name, data.list, require("./js-forms/data.json") === data, typeof promises.stat, typeof promises.readFile);
console.log(typeof globalThis?.process?.versions?.node, globalThis?.nope?.x);
{
  const t = async () => { throw new TypeError("x"); }; t().then(() => 0, ({ constructor }) => console.log(constructor === TypeError, constructor.name));
}
await new Promise((done) => setTimeout(done, 5));
{
  const h = ({ constructor: c }) => c; console.log(h(new TypeError("a")) === TypeError, h([]) === Array, h(new Date()) === Date, h(Promise.resolve()) === Promise);
}
await new Promise((done) => setTimeout(done, 5));
{
  class G { k = 2; *m(x = this.k, { y } = { y: x * 2 }) { let i = 0; while (i < 2) { yield x + y + i; i++; x++; } } async *n([p, q] = [1, 2]) { yield p; await null; yield q; } } console.log([...new G().m()], [...new G().m(5)]); (async () => { for await (const v of new G().n()) console.log(v); try { new G().n(null); } catch (e) { console.log("sync", e.name); } })();
}
await new Promise((done) => setTimeout(done, 5));
{
  Promise.reject(1).then(() => 0, (x) => { console.log(x); }).then((v) => console.log("then", v));
}
await new Promise((done) => setTimeout(done, 5));
