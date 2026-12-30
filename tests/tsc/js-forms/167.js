const f = (x) => { const m = x.map; return typeof m === "function" ? [...m.call(x, (v) => v * 2)] : "none"; }; console.log(f([1, 2]), f([1, 2].values()), f(new Set([5]).values()), f({}));
