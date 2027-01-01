var Ev = typeof globalThis !== "undefined" && globalThis.UIEvent ? globalThis.UIEvent : function (t) { this.type = t + "!"; }; const e = new Ev("x"); console.log(e.type);
