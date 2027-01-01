const I = {}; I.K = class extends Array {}; console.log(new I.K(), new I.K(1, 2), I.K.name, [I.K.name], I.K);
