function A(n){this.n=n} A.prototype.hi=function(){return this.n}; A.prototype.count=0; const a=new A(2); console.log(a.count++, a.count, new A(1).count);
