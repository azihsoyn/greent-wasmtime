class A{hi(){return 1}} class B extends A{hi(){return super.hi()+10}} const o={p:A.prototype}; o.p.hi=()=>5; console.log(new B().hi(), new A().hi());
