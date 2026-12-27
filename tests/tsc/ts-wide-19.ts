const tag = Symbol("tag"); const o = { [tag]: 1, a: 2 }; console.log(o, o[tag], Object.keys(o), JSON.stringify(o)); const p = { ...o }; console.log(p, p[tag]);
