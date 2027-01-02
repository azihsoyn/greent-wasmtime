class V extends Error { constructor(r, p) { super(); this.name = p ? "1:1" : "x"; this.reason = r; this.message = r; this.line = p; this.stack = ""; } }
V.prototype.name = ""; V.prototype.reason = ""; V.prototype.message = ""; V.prototype.line = undefined;
const m = new V("bad", 3); console.log(m.name, m.reason, m.line, m.message);
function f(x) { try { throw x; } catch (e) { console.log(e.name, e.reason, e.line); } } f(m); f(new V("q"));
