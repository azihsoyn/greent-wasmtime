const o = { Array: function Array(x) { return x; } }; console.log(o.Array(3), Array.isArray([1]), [1].map(Array.isArray), o.Array.name, new Array(3).length);
