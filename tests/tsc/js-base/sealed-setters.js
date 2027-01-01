class Tok { constructor(t, v) { this.type = t; this.value = v; this.flags = 0; Object.seal(this); } get quote() { return this.flags === 0 ? "" : this.flags === 1 ? "'" : '"'; } set quote(q) { this.flags = q === "'" ? 1 : 2; } get nlb() { return !!(this.flags & 4); } set nlb(x) { if (x) this.flags |= 4; } }
function make(t, v) { return new Tok(t, v); }
const t = make("string", "x"); t.quote = "'"; t.nlb = true; console.log(t.flags, t.quote, t.nlb);
var any = [make("a", 1)][0]; any.quote = '"'; console.log(any.quote);
try { "use strict"; any.zzz = 1; } catch (e) { console.log(e.message); } console.log(any.zzz);
