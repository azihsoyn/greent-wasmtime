var a = Object.freeze([1, 2]); try { a.push(3); } catch (e) { console.log(e.name, e.message); } a[0] = 9; console.log(a, Object.isFrozen(a));
