// `require("m").default`, files that hand on the exports of others, a cycle of
// files whose exports are functions, and what browserify joined.
const five = require("./js-whole/both.js").default, { default: again, k } = require("./js-whole/both.js");
const both = require("./js-whole/both.js"), on = require("./js-whole/hands-on.js");
console.log(five, again, k, both, both.default, on === both, on.default, on.k, require("./js-whole/hands-on.js").default);
const none = require("./js-whole/function.js").default, f = require("./js-whole/function.js");
console.log(typeof none, f(2), require("./js-whole/named.js").default, require("./js-whole/named.js").k);
const Umd = require("./js-whole/umd.js")["default"], { default: Same } = require("./js-whole/umd.js");
console.log(new Umd(3).go(), Umd === Same);
const Babel = require("./js-whole/babel.js")["default"], babel = require("./js-whole/babel-on.js");
console.log(new Babel().go(), new babel.default().go(), Object.keys(babel));
const glob = require("./js-whole/glob.js");
console.log(glob.sync("x"), new glob.Glob("z", function () {}).go(), typeof glob.GlobSync);
glob("y", function (e, l) { console.log(e, l); });
const joined = require("./js-whole/browserify.js"), older = require("./js-whole/browserify-2.js");
console.log(joined.k, joined.default(4), Object.keys(joined), older.default(5));
// Functions that ask what the global object has.
const root = typeof global == "object" && global && global.Object === Object && global;
function symbol() { var Symbol = root.Symbol; return Symbol ? Symbol.toStringTag : undefined; }
(function (global) { console.log(global.a, typeof global); })({ a: 1 });
console.log(String(symbol()), typeof global, root === globalThis, new root.Map([[1, 2]]).get(1));
const under = (typeof self == "object" && self.self === self && self) || (typeof global == "object" && global.global === global && global) || {};
function same(g) { return g.global === g && g.globalThis === g; }
console.log(typeof under.Symbol, same(under), global.global === globalThis);
