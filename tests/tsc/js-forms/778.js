class A{hi(){return this.x()} x(){return 5}} A.prototype.hi=(function(old){return function(){return "w"+old.call(this)}})(A.prototype.hi); console.log(new A().hi());
