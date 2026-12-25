function f(l) { if (typeof l["f-l/r"] === "function") return 1; return typeof l.reduce; } console.log(f([1]), f({}));
