const EventEmitter = require("events").EventEmitter, util = require("util");
function fac(sup) { return function (type) { this.n = (this.n || 0) + 1; return sup.apply(this, arguments); }; }
function E() { EventEmitter.call(this); } util.inherits(E, EventEmitter); E.prototype.emit = fac(E.super_.prototype.emit); E.prototype.listeners = fac(E.super_.prototype.listeners);
const e = new E(); e.on("data", (...a) => console.log("data", ...a)); console.log(e.emit("data", "my"), e.listeners("data").length, e.n);
function patch(x) { const was = x.emit; x.emit = fac(was); } const o = new EventEmitter(); patch(o); o.on("q", (a) => console.log("q", a)); console.log(o.emit("q", 3), o.n);
