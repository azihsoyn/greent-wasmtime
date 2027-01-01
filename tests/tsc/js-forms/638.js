var d = Math.random; var u = (function s(source) { function r(a) { return function () { return source() + a; }; } r.source = s; return r; })(d); const f = u.source(() => 5)(1); console.log(f());
