var Ev = globalThis.UIEvent ? globalThis.UIEvent : function (t) { this.type = t + "!"; }; const e = new Ev("x"); console.log(e.type);
