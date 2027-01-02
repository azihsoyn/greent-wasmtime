function F(m, cap) { if (!new.target) return new F(m, cap); this.message = m; Error.stackTraceLimit && cap && Error.captureStackTrace(this, F); }
F.prototype = Object.create(Error.prototype, { constructor: { value: F, writable: true, configurable: true } });
const e = F("hi", true); console.log(e instanceof Error, e.message, typeof e.stack);
const c = {}; console.log(Error.captureStackTrace(c), typeof c.stack);
const f = c ? Error.captureStackTrace(c) : 1; console.log(f);
