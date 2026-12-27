type Visitor<R> = { num(n: number): R; add(a: Expr, b: Expr): R }; interface Expr { accept<R>(v: Visitor<R>): R }
const num = (n: number): Expr => ({ accept: (v) => v.num(n) }); const add = (a: Expr, b: Expr): Expr => ({ accept: (v) => v.add(a, b) });
const evalV: Visitor<number> = { num: (n) => n, add: (a, b) => a.accept(evalV) + b.accept(evalV) }; const show: Visitor<string> = { num: String, add: (a, b) => `(${a.accept(show)}+${b.accept(show)})` };
const e = add(num(1), add(num(2), num(3))); console.log(e.accept(evalV), e.accept(show));
