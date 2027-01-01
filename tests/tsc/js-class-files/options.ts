export class B { v: any; constructor(o?: { k?: number }) { this.v = o === undefined ? "none" : o.k; } }
export class A { static R: any; static S: any = B; }
A.R = B;
