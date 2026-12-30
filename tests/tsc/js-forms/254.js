const f = (a) => isNaN(typeof a); const g = (a) => isNaN(!a); const h = (a) => isNaN(void a); console.log(f(1), g(1), h(1));
