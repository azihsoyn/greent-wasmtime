const I = {}; I.K = class extends Map {}; console.log(new I.K(), new I.K([[1, 2]]));
