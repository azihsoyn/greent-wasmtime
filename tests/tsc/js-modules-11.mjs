// Plugins of another file that extend the class they are given, which can be
// one written for ES5.
import { Parser, Plain } from "./js-bases/parser.mjs";
import marked, { upper } from "./js-bases/plugins.mjs";
import { make } from "./js-bases/errors.mjs";
console.log(Parser.parse("abc"), new Parser({}, "xy").left);
const Loud = Parser.extend(upper(), marked({ mark: "*" }));
console.log(Loud.parse("abc"), new Loud({}, "q") instanceof Parser, new Loud({}, "q").mark);
const Other = marked({ mark: "-" })(Plain);
console.log(new Other({}, "zz").parse(), new Other({}, "zz") instanceof Plain, new Other({}, "zz") instanceof Parser);
// Prototypes that get members as the program runs.
const First = make("First", Error, { count: (self) => () => self.issues.length, toString: (self) => () => "First: " + self.message });
const Second = make("Second", Error, { count: (self) => () => "none" });
const a = new First([1, 2]), b = new Second([3]);
console.log(a.count(), a.count(), b.count(), String(a), a.toString(), a.message, a instanceof Error, Object.keys(a));
console.log("count" in a, Object.getPrototypeOf(a) === Object.getPrototypeOf(new First([])), Object.getPrototypeOf(a) === Object.getPrototypeOf(b));
a.count = () => "given"; console.log(a.count(), new First([1]).count());
try { throw a; } catch (e) { console.log(e.message, e.issues); }
