const f = (v) => new v.constructor(v.buffer, v.byteOffset, v.length); console.log(f(new Uint8Array([1, 2])), f(new Float64Array([1.5])), f(new Int16Array([3, 4]).subarray(1)));
