// Instances from `Object.create(P.prototype)`, and prototypes without one.
function Schema(rules) { this.rules = rules; this.made = true; }
Schema.prototype.extend = function extend(more) {
  var result = Object.create(Schema.prototype);
  result.rules = this.rules.concat(more);
  result.extra = more;
  return result;
};
const schema = new Schema([1]).extend([2]).extend([3]);
console.log(schema.rules, schema.extra, schema.made, schema instanceof Schema, schema.extend([4]).rules.length);

// A table without a prototype.
function Table() {}
if (Object.create) {
  Table.prototype = Object.create(null);
  if (!new Table().__proto__) console.log("no prototype");
}
const table = new Table();
table["a"] = 1;
table.b = 2;
for (const k in table) console.log(k, table[k]);
console.log(Object.keys(table).length, "a" in table, "c" in table);

// Getters as Bublé writes them.
var Parser = function Parser(input) { this.input = input; this.depth = 2; };
var accessors = { nested: { configurable: true }, size: { configurable: true } };
accessors.nested.get = function () { return this.depth > 1; };
accessors.size.get = function () { return this.input.length; };
Parser.prototype.describe = function () { return [this.nested, this.size]; };
Object.defineProperties(Parser.prototype, accessors);
console.log(new Parser("abc").nested, new Parser("abc").describe());

// Properties of arrays.
class Lexer {
  constructor() { this.tokens = []; this.tokens.links = Object.create(null); }
  add(name, token) { this.tokens.push(token); this.tokens.links[name] = token; return this; }
}
const tokens = new Lexer().add("x", 1).add("y", 2).tokens;
const linksOf = (list) => list.links;
console.log(tokens.length, tokens.links.y, linksOf(tokens).x, tokens.other);

// `null` is a value.
const read = (x, k) => x[k];
const nested = { b: { c: true, d: null } };
console.log(read(read(nested, "b"), "d"), read(nested, "e"));
const match = "--a=1".match(/^--([^=]+)=(.*)$/);
console.log(match !== null && Array.isArray(match) && match.length === 3);
const month = 7;
console.log("0".concat(month), "".concat(2026, "/").concat(null));

// Classes as Babel makes them.
function _defineProperties(target, props) {
  for (var i = 0; i < props.length; i++) {
    var descriptor = props[i];
    descriptor.enumerable = descriptor.enumerable || false;
    descriptor.configurable = true;
    if ("value" in descriptor) descriptor.writable = true;
    Object.defineProperty(target, descriptor.key, descriptor);
  }
}
function _createClass(Constructor, protoProps, staticProps) {
  if (protoProps) _defineProperties(Constructor.prototype, protoProps);
  if (staticProps) _defineProperties(Constructor, staticProps);
  return Constructor;
}
var Amount = /*#__PURE__*/function () {
  function Amount(n) { this.n = n; }
  var _proto = Amount.prototype;
  _proto.show = function show() { return "<" + this.n + ">"; };
  return _createClass(Amount, [{
    key: "plus",
    value: function plus(m) { return new Amount(this.n + m); },
  }, {
    key: "double",
    get: function get() { return this.n * 2; },
    set: function set(v) { this.n = v / 2; },
  }], [{
    key: "of",
    value: function of(n) { return new Amount(n); },
  }, {
    key: "zero",
    get: function get() { return new Amount(0); },
  }]);
}();
var amount = Amount.of(4).plus(1);
amount.double = 6;
console.log(amount.show(), amount.double, Amount.zero.show());
