const { EventEmitter } = require("events"); const P = EventEmitter.prototype, e = new EventEmitter();
P.on.call(e, "q", (x) => console.log("a", x)); e.on("q", (x) => console.log("b", x)); P.once.call(e, "q", (x) => console.log("c", x));
console.log(e.emit("q", 1), P.emit.call(e, "q", 2), P.listenerCount.call(e, "q"), P.listeners.call(e, "q").length, P.eventNames.call(e), P.rawListeners.call(e, "q").length);
const f = () => console.log("f"); P.prependListener.call(e, "q", f); e.emit("q", 3); P.removeListener.call(e, "q", f); P.off.call(e, "z", f); e.emit("q", 4); P.setMaxListeners.call(e, 3); console.log(P.getMaxListeners.call(e), e.getMaxListeners()); P.removeAllListeners.call(e, "q"); console.log(e.emit("q", 5));
try { P.emit.call(e, "error", new Error("boom")); } catch (x) { console.log(x.message); }
const plain = Object.create(P); plain.on("q", (x) => console.log("plain", x)); console.log(plain.emit("q", 6), P.emit.call(plain, "q", 7), plain.listenerCount("q"));
