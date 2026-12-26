// A small Lisp: reader, environments, macros by functions, and tail calls.
class Sym { static table = new Map(); static of(n) { let s = Sym.table.get(n); if (!s) Sym.table.set(n, (s = new Sym(n))); return s; } constructor(n) { this.name = n; } toString() { return this.name; } }
class Env { constructor(outer, names = [], values = []) { this.vars = new Map(); this.outer = outer; names.forEach((n, i) => this.vars.set(n, values[i])); } find(s) { for (let e = this; e; e = e.outer) if (e.vars.has(s)) return e; throw new ReferenceError(`undefined: ${s}`); } get(s) { return this.find(s).vars.get(s); } }
class Lambda { constructor(params, body, env) { Object.assign(this, { params, body, env }); } }
const tokens = (src) => src.replace(/;.*$/gm, "").match(/"(?:\\.|[^"])*"|[()']|[^\s()']+/g) ?? [];
function read(ts) { const t = ts.shift(); if (t === undefined) throw new SyntaxError("unexpected end"); if (t === "'") return [Sym.of("quote"), read(ts)]; if (t === "(") { const l = []; while (ts[0] !== ")") l.push(read(ts)); ts.shift(); return l; } if (t === ")") throw new SyntaxError("unexpected )"); if (t[0] === '"') return JSON.parse(t); return isNaN(t) ? (t === "#t" ? true : t === "#f" ? false : Sym.of(t)) : Number(t); }
const show = (x) => Array.isArray(x) ? `(${x.map(show).join(" ")})` : typeof x === "string" ? JSON.stringify(x) : x === true ? "#t" : x === false ? "#f" : x instanceof Lambda ? "#<lambda>" : typeof x === "function" ? "#<native>" : String(x);
const [IF, DEF, SET, FN, BEGIN, QUOTE, LET] = ["if", "define", "set!", "lambda", "begin", "quote", "let"].map(Sym.of);
function evaluate(x, env) {
  while (true) {
    if (x instanceof Sym) return env.get(x);
    if (!Array.isArray(x)) return x;
    const [op, ...rest] = x;
    if (op === QUOTE) return rest[0];
    if (op === IF) { x = evaluate(rest[0], env) !== false ? rest[1] : rest[2]; continue; }
    if (op === DEF) { if (Array.isArray(rest[0])) { const [[name, ...ps], ...body] = rest; env.vars.set(name, new Lambda(ps, [BEGIN, ...body], env)); return name; } env.vars.set(rest[0], evaluate(rest[1], env)); return rest[0]; }
    if (op === SET) { env.find(rest[0]).vars.set(rest[0], evaluate(rest[1], env)); return null; }
    if (op === FN) return new Lambda(rest[0], [BEGIN, ...rest.slice(1)], env);
    if (op === LET) { env = new Env(env, rest[0].map(([n]) => n), rest[0].map(([, v]) => evaluate(v, env))); x = [BEGIN, ...rest.slice(1)]; continue; }
    if (op === BEGIN) { for (const e of rest.slice(0, -1)) evaluate(e, env); x = rest[rest.length - 1]; continue; }
    const f = evaluate(op, env), args = rest.map((a) => evaluate(a, env));
    if (typeof f === "function") return f(...args);
    env = new Env(f.env, f.params, args); x = f.body;
  }
}
const global = new Env(null); const native = { "+": (...a) => a.reduce((x, y) => x + y, 0), "-": (a, b) => b === undefined ? -a : a - b, "*": (...a) => a.reduce((x, y) => x * y, 1), "<": (a, b) => a < b, "=": (a, b) => a === b, car: (l) => l[0], cdr: (l) => l.slice(1), cons: (a, l) => [a, ...l], "null?": (l) => l.length === 0, list: (...a) => a, append: (...a) => [].concat(...a), "string-append": (...a) => a.join("") };
for (const [k, v] of Object.entries(native)) global.vars.set(Sym.of(k), v);
const run = (src) => { const ts = tokens(src); let r; while (ts.length) r = evaluate(read(ts), global); return show(r); };
console.log(run("(define (fact n) (if (< n 2) 1 (* n (fact (- n 1))))) (fact 20)"), run("(let ((x 2) (y 3)) (* x y))"), run("'(a \"b\" (1 #t))"));
console.log(run("(define (map f l) (if (null? l) '() (cons (f (car l)) (map f (cdr l))))) (map (lambda (x) (* x x)) (list 1 2 3))"), run("(define c 0) (set! c 5) c"), run("car"), run("(lambda (x) x)"));
for (const bad of ["(foo)", "(+ 1", ")"]) try { console.log(run(bad)); } catch (e) { console.log(e.name, e.message); }
console.log(run("(define (qs l) (if (null? l) l (let ((p (car l)) (r (cdr l))) (append (qs (filter (lambda (x) (< x p)) r)) (list p) (qs (filter (lambda (x) (if (< x p) #f #t)) r)))))) (define (filter f l) (if (null? l) l (if (f (car l)) (cons (car l) (filter f (cdr l))) (filter f (cdr l))))) (qs (list 3 1 2 5 4))"));
console.log(run("(define (fib n) (if (< n 2) n (+ (fib (- n 1)) (fib (- n 2))))) (fib 20)"), run("(define (loop i a) (if (= i 0) a (loop (- i 1) (+ a i)))) (loop 30000 0)"));
