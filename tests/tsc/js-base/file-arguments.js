var isKind = function (v, k) { return Object.prototype.toString.call(v) === "[object " + k + "]"; }; var f = isKind(arguments, "Arguments") ? function (v) { return isKind(v, "Arguments"); } : null; (function () { console.log(f(arguments), f([])); })(1);
console.log(typeof arguments, arguments.length);
