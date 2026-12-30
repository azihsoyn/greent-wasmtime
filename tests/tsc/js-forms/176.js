var apply; function g(f) { return function () { var ps = []; return ps.push.apply(ps, arguments) < 1 ? 0 : ps; }; } console.log(g((a, b) => a + b)(1, 2));
