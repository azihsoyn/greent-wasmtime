function f(l) { var out = []; for (var i = 0, j = -1; i < l.length; i++) { g(l[i]); } out.length = j + 1; function g(v) { out[++j] = v; } return out; } console.log(f([1, 2]));
