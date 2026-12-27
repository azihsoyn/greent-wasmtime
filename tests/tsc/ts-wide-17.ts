interface L { log(s: string): number } class T<X> { v?: X; } const LT = new T<L>(); function p<X>(t: T<X>, f: X): X { return f; } console.log(p(LT, { log: (s) => s.length }).log("abc"));
