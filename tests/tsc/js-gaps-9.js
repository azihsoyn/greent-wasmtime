// Names of functions of the language, `Error.captureStackTrace` and `EvalError`.
{ console.log(String(Math.max), Math.max.name, `${parseInt}`, String(isNaN), [Object.keys].map((f) => f.name)); }
{ const e = {}; Error.captureStackTrace(e); console.log(typeof e.stack); }
{ function f(o) { if (Error.captureStackTrace) Error.captureStackTrace(o, f); return o; } const e = f(new TypeError("m")); console.log(e.stack.split("\n")[0], typeof f({ a: 1 }).stack); }
{ class X extends Error { constructor(m) { super(m); Error.captureStackTrace(this, X); this.name = "X"; } } console.log(String(new X("a"))); }
{ const e = new EvalError("x"); console.log(e.name, e instanceof EvalError, e instanceof Error, e.message); try { decodeURIComponent("%"); } catch (e) { console.log(e.name, e instanceof URIError); } }
{ function $$x() { } console.log($$x.name); }
