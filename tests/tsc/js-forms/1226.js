const { EventEmitter } = require("events"); const D = Symbol("d"); const m = new EventEmitter(); m.on(D, (a) => console.log("d", a)); console.log(m.emit(D, 5), m.eventNames(), m.listenerCount(D));
