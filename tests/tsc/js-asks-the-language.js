// What published packages ask about the language, to run in old engines.
const show = (name, value) => console.log(name, value);

// Whether something is there.
const hasSymbol = typeof Symbol === "function" && typeof Symbol.iterator === "symbol";
const isView = typeof ArrayBuffer !== "undefined" && ArrayBuffer.isView;
const perf = typeof performance === "object" && performance && typeof performance.now === "function" ? performance : Date;
show("symbol", hasSymbol);
show("view", [isView(new Uint8Array(1)), isView([1])]);
show("now", typeof perf.now());
if (Object.getOwnPropertySymbols) {
  const named = Symbol("named");
  const symbols = Object.getOwnPropertySymbols({ [named]: 1, a: 2 });
  show("symbols", [symbols.length, String(symbols[0])]);
}
const fallback = Object.hasOwn || function () { throw new Error("not called"); };
show("hasOwn", fallback({ a: 1 }, "a"));

// Methods of the prototypes under other names.
var has = Object.prototype.hasOwnProperty, toString = {}.toString, slice = [].slice;
show("own", [has.call({ a: 1 }, "a"), has.call(Object.prototype, "toString"), has.call({}, "toString")]);
show("tag", [toString.call([]), toString.call(null), toString.call(/a/)]);
show("slice", (function () { return slice.call(arguments, 1); })(1, 2, 3));
show("enumerable", [Object.propertyIsEnumerable.call({ a: 1 }, "a"), !{ toString: null }.propertyIsEnumerable("toString")]);
show("iterator", [typeof [][Symbol.iterator], typeof Array.prototype[Symbol.iterator]]);

// The same names for other things in functions.
function other() {
  var slice = String.prototype.slice, has = Object.keys;
  return [slice.call("abc", 1), has({ x: 1 })];
}
show("other", other());

// Methods by names that are only known when the program runs.
const lists = {};
["push", "sort", "join"].forEach(function (name) {
  var method = Array.prototype[name];
  lists[name] = function (list) { return method.apply(list, slice.call(arguments, 1)); };
});
const list = [3, 1];
show("methods", [lists.push(list, 2), lists.sort(list), lists.join(list, "-")]);

// Whether an object has methods of its own.
const plain = (x) => [x.toString !== Object.prototype.toString, x.valueOf === Object.prototype.valueOf, typeof x.toString];
show("plain", plain({ a: 1 }));
show("own text", plain({ toString() { return "x"; } }));
show("date", plain(new Date(0)));
show("list", plain([1]));
show("class", ((x) => x.constructor === RegExp)(/a/));

// Classes of the language as values.
const arrayFor = (max) => max <= 256 ? Uint8Array : max <= 65536 ? Uint16Array : null;
const Small = arrayFor(10), numbers = new Small(2);
numbers[0] = 300;
show("typed", [numbers[0], numbers.length, new (arrayFor(300))([1, 2])[1], arrayFor(1e9), Small === Uint8Array]);
