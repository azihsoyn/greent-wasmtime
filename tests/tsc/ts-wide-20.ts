const tag = Symbol("tag"); const k = "c" + 1; const o = { [tag]: 1, a: 2, [k]: 3 }; console.log(o); console.log(o[tag]); console.log(Object.keys(o), JSON.stringify(o)); console.log({ ...o });
