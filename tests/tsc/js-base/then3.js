const o = {}; o.then = (f) => f(6); (async () => { console.log(await o); })();
