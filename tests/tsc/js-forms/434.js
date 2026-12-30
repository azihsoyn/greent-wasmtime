class C { rm() { for (let id in this.ix) { this.ix[id] = 1; } return "ok"; } } const c = new C(); console.log(c.rm()); c.ix = { a: 2 }; c.rm(); console.log(c.ix);
