const { hasOwn } = { hasOwn: Function.call.bind(Object.prototype.hasOwnProperty) }; console.log(hasOwn({ a: 1 }, "a"), hasOwn({ a: 1 }, "b"));
