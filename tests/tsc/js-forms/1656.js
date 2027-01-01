const I = {}; I.K = class extends Array { f() { return 1; } }; const a = new I.K(); console.log(a.length, a);
