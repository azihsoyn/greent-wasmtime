class R { stop() { return "stop"; } } const o = {}; Object.setPrototypeOf(o, Object.create(R.prototype)); console.log(typeof o.stop, "stop" in o, o.stop());
