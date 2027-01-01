console.log(Reflect.isExtensible({}), Reflect.preventExtensions({})); const o = {}; console.log(Reflect.setPrototypeOf(o, null), Object.getPrototypeOf(o));
