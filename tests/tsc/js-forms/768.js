class A{constructor(n){this.n=n} hi(){return this.n}} const p=A.prototype; const old=p.hi; p.hi=function(){return "new "+old.call(this)}; console.log(new A(4).hi());
