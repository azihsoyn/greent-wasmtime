class A { toJSON() { return { z: 1 }; } } console.log(JSON.stringify([new A()]));
