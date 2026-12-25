// Methods that a prototype gets under names that are only known when the
// program runs.
function each(list, f) {
  for (var i = 0; i < list.length; i++) f(list[i], i, list);
  return list;
}
function Wrap(value) {
  if (value instanceof Wrap) return value;
  if (!(this instanceof Wrap)) return new Wrap(value);
  this._value = value;
}
Wrap.VERSION = "1";
Wrap.prototype.value = function () { return this._value; };
function mixin(of) {
  each(Object.keys(of), function (name) {
    var f = Wrap[name] = of[name];
    Wrap.prototype[name] = function () {
      var args = [this._value];
      Array.prototype.push.apply(args, arguments);
      return Wrap(f.apply(Wrap, args));
    };
  });
  return Wrap;
}
mixin({
  first: function (list) { return list[0]; },
  add: function (list, n) { return list.concat([n]); },
  size: function (list) { return list.length; },
});
each(["pop", "push"], function (name) {
  var method = Array.prototype[name];
  Wrap.prototype[name] = function () { method.apply(this._value, arguments); return this; };
});
each(["join"], function (name) {
  var method = Array.prototype[name];
  Wrap.prototype[name] = function () { return method.apply(this._value, arguments); };
});
console.log(Wrap([1, 2]).push(3, 4).pop().value());
console.log(new Wrap([1, 2]).add(5).join("-"), Wrap([7]).first().value(), Wrap([7, 8]).size().value());
var once = Wrap([1]);
console.log(Wrap(once) === once, Wrap.VERSION, Wrap.first([3, 4]), once instanceof Wrap);
try { once.missing(); } catch (e) { console.log(e instanceof TypeError); }

// `Object.prototype` as a value, and symbols' methods.
var proto = Object.prototype;
const differs = (x, name) => x[name] !== proto[name];
console.log(differs({ a: 1 }, "a"), typeof proto["toString"], proto["nothing"]);
const mark = Symbol("mark");
console.log(Symbol.prototype.valueOf.call(mark) === mark, Symbol.prototype.toString.call(mark));
