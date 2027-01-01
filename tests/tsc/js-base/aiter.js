class A { async *[Symbol.asyncIterator]() { yield 1; yield 2; } } (async () => { for await (const x of new A()) console.log(x); })();
