const Event = typeof globalThis !== "undefined" && globalThis.Event ? globalThis.Event : null;
function U(type, d) { const self = Reflect.construct(Event, [type || "", d], new.target || U); self.view = (d && d.view) || null; return self; }
U.prototype = Object.create(Event.prototype, { constructor: { value: U, writable: true, configurable: true }, hi: { value: function () { return this.type + this.view; } } });
Object.setPrototypeOf(U, Event);
const u = new U("t", { bubbles: true, view: 3 }); console.log(u.type, u.bubbles, u.view, u.hi(), u instanceof U, u instanceof Event);
{ const e = new Event("x", { bubbles: true }); console.log(e.bubbles, e.composed, e.cancelable, e.returnValue, e.srcElement, typeof e.timeStamp); e.preventDefault(); console.log(e.defaultPrevented);
const f = new Event("y", { cancelable: true }); f.preventDefault(); console.log(f.returnValue, f.bubbles); console.log(Object.keys(e));
const t = new EventTarget(); t.addEventListener("x", (v) => console.log(v.srcElement === t, v.type)); t.dispatchEvent(e); const c = new CustomEvent("z", { detail: 4, bubbles: true }); console.log(c.detail, c.bubbles); }
