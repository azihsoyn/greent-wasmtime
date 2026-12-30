const p = Array.prototype; console.log(Object.getOwnPropertyNames(p).includes("map"), Object.keys(p), "map" in p, p.hasOwnProperty("map"));
