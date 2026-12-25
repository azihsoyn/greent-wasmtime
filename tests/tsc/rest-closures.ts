[1, 2].forEach((...a: any[]) => { console.log(a.length); }); [1, 2].forEach((...a: any[]) => console.log(...a));
function on(f: (x: number, y: string) => void): void { f(1, "s"); } on((...a: any[]) => { console.log(a); }); on((x, ...a: any[]) => console.log(x, a)); on((x, y, ...a: any[]) => console.log(x, y, a)); on(function (...a: unknown[]) { console.log(a.length, a); });
const f: (x: number, y: number) => number = (...a: number[]) => a[0] + a[1]; console.log(f(1, 2)); console.log([3, 4].map((...a: any[]) => a.length)); console.log([3, 4].map((...a) => a.length));
let n = 0; const g: (x: number) => void = (...a: number[]) => { n += a[0]; }; g(5); g(6); console.log(n);
