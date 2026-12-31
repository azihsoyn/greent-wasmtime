const f=d=>d.getYear(); console.log(f(new Date(0)), f({getYear(){return "own"}}));
