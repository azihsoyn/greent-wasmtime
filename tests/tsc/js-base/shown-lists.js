class A extends Uint8Array {} class B extends Map {} class C extends Set {} class D extends Promise {} class E extends Float64Array {} class F extends ArrayBuffer {} class G extends Array {}
console.log(new A(2), new E(1), new B([[1, 2]]), new C([1]), new G(1, 2), { a: new A(1) }, [new E(2)]); console.log(new A(0), new B(), Buffer.from("a"));
