const p = Array.prototype; console.log(typeof p, typeof p.map, p.map === [].map, p.map.call([1, 2], (x) => x * 2));
