class T { x = 1; }
function f(t?: T | null): void { if (t) console.log("t"); else console.log("none"); }
const v: any = JSON.parse("null"); f(v); const w: any = new T(); f(w); const u: any = undefined; f(u);
function g(t: T | null | number): void { console.log(t === null, typeof t); } g(v); g(w); g(JSON.parse("5"));
