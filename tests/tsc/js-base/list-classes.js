// Classes that extend `Array`: methods of their own, and more properties.
{ class L extends Array { push(...xs) { console.log("push", xs.length); return super.push(...xs); } } const l = new L(); console.log(l.push(1, 2), l.length); }
{ class St extends Array { constructor() { super(); this.max = 3; } push(x) { return super.push(x); } } const s = new St(); s.push(1); s.other = "q"; console.log(s, s.max); }
{ class L extends Array {} const l = new L(); l.push(1); console.log(l.valueOf() === l, l.hasOwnProperty("length"), l.hasOwnProperty(0), l.hasOwnProperty(4), Array.isArray(l)); }
