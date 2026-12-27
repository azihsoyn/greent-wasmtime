const Named = (B) => class Named extends B { static make() { return new Named(); } l = "x"; };
class U { hi() { return "hi"; } } class A extends Named(U) {} console.log(new A().hi(), new A().l, A.make().l, A.make().hi());
