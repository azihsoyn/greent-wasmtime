const h = e => { class t extends Error { _tag = e; constructor(t) { let n = t && `message` in t ? t.message : void 0; super(n), t && Object.assign(this, t); } static is(x) { return x instanceof t; } } return t; };
var x = class extends h(`Unhandled`) { constructor(e) { super({ message: "m" + e.cause, cause: e.cause }); } }, S = class extends h(`Other`) { constructor(e) { super({ message: "o", value: e }); } };
const a = new x({ cause: 1 }), b = new S(2);
console.log(a.message, a._tag, a instanceof x, x.is(a), S.is(a), b.value, b._tag, a instanceof Error);
var n = class e extends Error { _tag = `Panic`; static is(t) { return t instanceof e } constructor(e) { super(e.message, e.cause === void 0 ? void 0 : { cause: e.cause }), Object.assign(this, e); } };
console.log(n.is(new n({ message: "q" })), new n({ message: "q" }).message);
