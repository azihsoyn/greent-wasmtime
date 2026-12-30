const mk = (s) => { var f = function (d) { return s + d; }; f.toString = function () { return s; }; return f; }; const g = mk("%Y"); console.log(String(g), g + "", `${g}`, g(1), g.toString());
