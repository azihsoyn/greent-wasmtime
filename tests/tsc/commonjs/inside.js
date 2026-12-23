function g2(a) { const { join: j, basename } = require("path"), n = 2; const g = basename => basename + n; return [j(a, "c"), basename(a), g(1), { basename }.basename("q/r")]; } console.log(g2("a/b")); { const b = require("path").extname; console.log(b("x.js")); }
const h = () => { const EventEmitter = require("events"); const e = new EventEmitter(); e.on("a", x => console.log(x)); return e; }; h().emit("a", 1);
if (require.main === module) { const { join } = require("path"); console.log(join("a", "..")); }
function f() { const p = require("path"); return p.basename("a/b"); } console.log(f());
