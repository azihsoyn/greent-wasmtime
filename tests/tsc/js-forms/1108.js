var ex = [{ name: "g", re: "a+", p: function (x) { return x; } }, { name: "h", re: "b", p: function (x) { return x; } }]; ex.forEach(function (e) { e.obj = 1 + e.re; }); console.log(ex[0].obj);
