const o = { x: eval, y: [eval] }; console.log(typeof o.x, o.x(3), o.x === o.y[0], o.x.name);
