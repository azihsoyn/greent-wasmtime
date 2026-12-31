const f=(d)=>{ if (d instanceof Date) return d.getYear(); return d.toGMTString() }; console.log(f(new Date(0)), f({toGMTString(){return "own"}}));
