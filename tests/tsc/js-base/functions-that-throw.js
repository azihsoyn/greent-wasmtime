// A parameter with the name of a function that only throws.
(function () { const m = new Map([["a", (l) => l[0]]]); function call(f, ...a) { return f(...a); } console.log(call(m.get("a"), ["x", 2])); })();
(function () { const f = (x) => { throw new Error("z"); }; try { f(3); } catch (e) { console.log(e.message); } })();
