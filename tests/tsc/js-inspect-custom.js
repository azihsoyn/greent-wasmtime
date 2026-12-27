// Classes that say what `console.log` prints.
(function () { class L { [Symbol.for("nodejs.util.inspect.custom")]() { return "L!"; } } console.log(new L(), [new L()], { a: new L() }); })();
(function () { class L { v = 1; } L.prototype[Symbol.for("nodejs.util.inspect.custom")] = function () { return "L" + this.v; }; console.log(new L(), `${typeof new L()}`); })();
(function () { const inspect = Symbol.for("nodejs.util.inspect.custom"); class P { constructor(x) { this.x = x; } [inspect](depth, options, f) { return "P<" + f(this.x) + ">"; } } console.log(new P([1, "a"]), new P(new P(2))); })();
(function () { const k = Symbol.for("app.key"); const o = { [k]: 5 }; console.log(o[k], o[Symbol.for("app.key")], Symbol.keyFor(k), k === Symbol.for("app.key"), k.toString()); })();
(function () { class V { [Symbol.for("nodejs.util.inspect.custom")]() { return { v: 1 }; } } console.log(new V()); })();
(function () { const util = require("util"); class V { [util.inspect.custom]() { return "V"; } } console.log(new V()); })();
