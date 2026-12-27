const filter = <A>(f: (a: A) => boolean) => (s: A[]): A[] => s.filter(f);
const map = <A, B>(f: (a: A) => B) => (s: A[]): B[] => s.map(f);
class Box<T> { xs: T[]; constructor(xs: T[]) { this.xs = xs; }
  pipe<A>(a: (s: T[]) => A): A;
  pipe<A, B>(a: (s: T[]) => A, b: (s: A) => B): B;
  pipe(...fs: ((s: any) => any)[]): any { return fs.reduce((s, f) => f(s), this.xs as any); } }
console.log(new Box([1, 2, 3]).pipe(filter((n) => n > 1), map((n) => n + "!")));
