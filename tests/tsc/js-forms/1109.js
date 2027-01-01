var o = { name: "g", p: function (x) { return this.name + x; } }, l = [o]; l.forEach(function (e) { e.obj = 1; }); console.log(o.obj, o.p(2));
