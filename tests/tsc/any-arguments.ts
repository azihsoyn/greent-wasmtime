// Calls of an `any` with fewer, more and spread arguments.
const f: any = (a: number, ...r: number[]) => a + r.length;
const xs: any = [1, 2, 3]; console.log(f(...xs), f(1), f(1, 2, 3), f(...xs, 9));
const g: any = () => "none"; console.log(g(1, 2), g(...xs));
class C { m(a: string, b?: number): string { return a + b; } v(...r: any[]): any { return r; } } const c: any = new C();
console.log(c.m("x"), c.m("x", 1), c.m("x", 1, 2), c.v(), c.v(1, "a"), c.v(...xs));
xs.push(4, 5); xs.push(...[6, 7]); xs.splice(1, 1, "q", "r"); console.log(xs, xs.concat([1], 2));
xs.unshift(); console.log(xs.length, xs.push());
