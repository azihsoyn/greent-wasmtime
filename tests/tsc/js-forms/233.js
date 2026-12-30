var A = class { f() { return 1; } }; var B = A; class C extends B { g() { return this.f() + 1; } } console.log(new C().g(), new C() instanceof A, new B().f());
