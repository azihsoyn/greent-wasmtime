var l = [{ name: "g", p: function (x) { return x; } }, { name: "h", p: function (x) { return x; } }]; for (var i = 0; i < 2; i++) { l[i].obj = 1; } console.log(l[0].obj, l[0].p(2));
