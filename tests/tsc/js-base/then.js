class A { then(f) { f(5); } } (async () => { console.log(await new A()); console.log(await Promise.resolve(new A())); })();
