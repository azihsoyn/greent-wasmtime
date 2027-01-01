const f = (v) => { Promise.resolve(3).then(v).then((x) => console.log("then", x)); }; f(5); f(undefined); f((x) => x + 1);
