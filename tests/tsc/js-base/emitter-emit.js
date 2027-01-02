const EventEmitter = require("events").EventEmitter, util = require("util");
const P = EventEmitter.prototype, em = P.emit;
class K extends EventEmitter { emit(...a) { console.log("own"); return em.apply(this, a); } } const k = new K(); k.on("q", (x) => console.log(x)); console.log(k.emit("q", 1));
function E() { EventEmitter.call(this); } util.inherits(E, EventEmitter); const sup = E.super_.prototype.emit; console.log(sup === em, E.super_ === EventEmitter);
E.prototype.emit = function () { console.log("E"); return sup.apply(this, arguments); }; const e = new E(); e.on("q", (x) => console.log(x)); console.log(e.emit("q", 2));
