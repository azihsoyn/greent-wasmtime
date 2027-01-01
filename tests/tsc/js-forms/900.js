const f = (P) => { const Parent = P?.Parent ?? Object; class D extends Parent { } return D; }; const c = "captureStackTrace" in Error ? 1 : 2; console.log(c, new (f({ Parent: Error }))("a").message);
