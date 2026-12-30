console.log(Reflect.ownKeys(Map.prototype).length > 8, Object.getOwnPropertyDescriptor(Map.prototype, "size") !== undefined, typeof Object.getOwnPropertyDescriptor(Array.prototype, "map").value);
