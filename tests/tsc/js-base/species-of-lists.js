class B extends Array { static get [Symbol.species]() { return B; } } console.log(new B(1, 2).map((x) => x) instanceof B, new B(1, 2));
class A extends Array { static get [Symbol.species]() { return Array; } } console.log(new A(1, 2).map((x) => x) instanceof A);
class C extends Array {} console.log(new C(1, 2).filter((x) => x > 1), new C(1, 2).slice(1) instanceof C);
