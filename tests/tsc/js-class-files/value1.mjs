import { A, B } from "./options.ts"; const f = (x) => x.R, g = (x) => x.S; const R = f(A), s = g(A); console.log(new R({ k: 3 }).v, new s({ k: 4 }).v, new A.R({ k: 5 }).v, new B({ k: 6 }).v);
