const EventEmitter = require("events").EventEmitter;
const em = EventEmitter.prototype.emit;
const o = new EventEmitter(); o.on("q", (x) => console.log("o", x)); console.log(em.call(o, "q", 1), em.apply(o, ["q", 2]));
class K extends EventEmitter {} const k = new K(); k.on("q", (x) => console.log("k", x)); console.log(em.call(k, "q", 1), k.listenerCount("q"));
class L extends EventEmitter { emit(...a) { return super.emit(...a); } } const l = new L(); l.on("q", (x) => console.log("l", x)); console.log(l.emit("q", 1), em.call(l, "q", 2));
