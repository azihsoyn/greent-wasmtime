class C { constructor() { this.ix = undefined; } rm() { for (let id in this.ix) console.log(id); return 1; } } console.log(new C().rm());
