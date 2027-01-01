var l = [{ name: "g", p: function (x) { return x; } }, { name: "h", p: function (x) { return x; } }]; l.forEach(function (e) { e.obj = 1; }); console.log(l[0].obj, l[0].p(2));
