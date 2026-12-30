const b = new ArrayBuffer(2); console.log(b.length); const g = (x) => x.byteLength + ":" + x.length; console.log(g(b));
