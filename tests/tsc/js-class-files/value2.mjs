import { A, B } from "./extends.ts"; const f = (x) => x.R; const R = f(A); console.log(new R({ k: 3 }).v); new R({ read() { console.log("read"); } });
