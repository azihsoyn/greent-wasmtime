class A{hi(){return 1}} const old=A.prototype.hi; A.prototype.hi=function(){return 2}; console.log(old.name, old===A.prototype.hi, old(), new A().hi(), new A());
