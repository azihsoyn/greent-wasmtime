function D() {} const x = new D(); console.log(x instanceof D); const f = (y) => y instanceof D; console.log(f(x), f({}));
