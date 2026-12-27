function D(v) { this.v = v; } D.config = function (o) { for (var p in o) this[p] = o[p]; return this; }; D.config({ precision: 5 }); console.log(D.precision);
