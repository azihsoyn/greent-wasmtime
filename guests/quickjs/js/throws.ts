type T = string;
const s: T = "x";
function f(x: number): never { throw new Error(`thrown at line 3, x=${x}`); }
f(1);
