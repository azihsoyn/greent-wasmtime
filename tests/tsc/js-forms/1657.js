const I = {}; I.K = class extends Array { constructor(x) { super(); this.push(x); } }; const a = new I.K(4); console.log(a.length, a);
