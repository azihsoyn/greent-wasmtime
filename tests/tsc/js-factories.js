// A class made by a function that is called once and names itself, as in
// big.js and bignumber.js, with a prototype that is an object outside.
(function () {
  var Big, PLACES = 20, P = {}, UNDEFINED = void 0;
  function _Big_() {
    function Big(n) {
      var x = this;
      if (!(x instanceof Big)) return n === UNDEFINED ? _Big_() : new Big(n);
      x.n = n;
      x.constructor = Big;
    }
    Big.prototype = P;
    Big.PLACES = PLACES;
    return Big;
  }
  P.plus = function (m) { return new this.constructor(this.n + m); };
  P.show = P.text = function () { return "<" + this.n + ">"; };
  Big = _Big_();
  Big["default"] = Big.Big = Big;
  console.log(Big(3).plus(4).show(), new Big(1).text(), Big.PLACES);
  try { Big(); } catch (e) { console.log("thrown"); }
})();

var Num;
function clone(config) {
  var P = Made.prototype = { constructor: Made, toString: null, valueOf: null }, ONE = new Made(1), places = 5;
  function Made(v) {
    var x = this;
    if (!(x instanceof Made)) return new Made(v);
    if (Made.DEBUG) throw Error("debug");
    x.v = v;
  }
  Made.clone = clone;
  Made.config = Made.set = function (o) { places = o.places; return Made; };
  P.plus = P.add = function (o) { return new Made(this.v + o + ONE.v); };
  P.toString = function () { return this.v + "@" + places; };
  if (config != null) Made.set(config);
  return Made;
}
Num = clone();
Num.set({ places: 7 });
console.log(Num(3).plus(4).toString(), String(new Num(1).add(1)), Num.DEBUG, Num.missing);

// A class that a call would make, of what only the call knows.
class Matcher { constructor(p) { this.p = p; } }
const withDefaults = (of) => {
  const orig = of, made = {};
  made.Matcher = class Matcher extends orig.Matcher { constructor(p) { super(p + 1); } };
  return made;
};
console.log(typeof withDefaults, new Matcher(2).p);

// Properties of regular expressions and arrays.
const pattern = Object.assign(new RegExp("^a$", "i"), { _glob: "a" });
const globOf = (x) => x._glob;
console.log(pattern, globOf(pattern), pattern.test("A"), Object.keys(pattern));
const tokens = [];
tokens.push(1);
tokens.links = { a: 1 };
console.log(tokens, Object.keys(tokens), "links" in tokens, JSON.stringify(tokens));
for (const k in tokens) console.log(k);

// The global `crypto`.
const has = typeof crypto != "undefined" && crypto && (crypto.getRandomValues || crypto.randomBytes);
console.log(!!has, crypto.getRandomValues(new Uint32Array(3)).length, crypto.randomUUID().length);
