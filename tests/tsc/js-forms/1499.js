class K extends Array { f() { return 1; } } const I = { K }; const a = new I.K(); console.log(a.length, a); const b = new I.K(1, 2); console.log(b.length, b, new I.K(3).length);
