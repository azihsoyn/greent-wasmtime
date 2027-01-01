class A{constructor(n){this.n=n} hi(){return this.n}} const old=A.prototype.hi; A.prototype.hi=function(){return "new "+old.call(this)}; console.log(new A(4).hi());
