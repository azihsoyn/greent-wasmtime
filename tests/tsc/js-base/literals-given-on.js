;(function (global, factory) { typeof exports === 'object' && typeof module !== 'undefined' ? module.exports = factory() : global.moment = factory() }(this, (function () { 'use strict';
  var locales = {}, baseConfig = { a: 1 }, g;
  function Locale(config) { if (config != null) { this.set(config); } }
  Locale.prototype.set = function (c) { for (var k in c) this["_" + k] = c[k]; };
  function gs(key, values) { var data; if (key) { if (isU(values)) data = locales[key]; else data = define(key, values); if (data) g = data; } return g._abbr; }
  function isU(x) { return x === void 0; }
  function define(name, config) { if (config !== null) { config.abbr = name; locales[name] = new Locale(config); gs(name); return locales[name]; } else { delete locales[name]; return null; } }
  gs('en', { eras: [{ name: 'AD' }], ord: function (n) { return n + 'th'; } });
  return { f: function () { return gs(); } };
})));
console.log(module.exports.f());
