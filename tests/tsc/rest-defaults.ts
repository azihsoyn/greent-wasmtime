function f(a: number = 1, ...r: number[]): number { return a + r.length; }
class A { z: number; constructor(z: number = 3, ...q: number[]) { this.z = z + q.length; } m(a: number = 1, ...r: number[]): number { return a + r.length; } }
const g = (a: number = 1, ...r: number[]): number => a + r.length;
console.log(f(), f(5, 6), new A().z, new A(1, 2).z, new A().m(), new A().m(4, 4), g(), g(2, 2));
