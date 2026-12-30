const all = [Map, Array]; const o = new all[0](); console.log(all[0].prototype === Map.prototype, all[1].prototype === Object.getPrototypeOf([]), typeof all[0].prototype.get);
