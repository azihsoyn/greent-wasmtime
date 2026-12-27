class Money { readonly cents: number; readonly cur: string; constructor(cents: number, cur = "USD") { this.cents = cents; this.cur = cur; }
  static zero() { return new this(0); } static parse(s: string): Money { const [a, c] = s.split(" "); return new this(Math.round(parseFloat(a) * 100), c); } static many(...ns: number[]) { return ns.map((n) => new this(n, "EUR")); }
  plus(o: Money) { return new Money(this.cents + o.cents, this.cur); } toString() { return `${(this.cents / 100).toFixed(2)} ${this.cur}`; } }
class Euro extends Money { toString() { return "€" + super.toString(); } }
console.log(String(Money.zero()), `${Money.parse("1.25 GBP")}`, Money.many(1, 2).join("|"), Euro.many(5)[0].toString(), Euro.zero().toString(), Euro.parse("3 X").plus(Money.zero()).toString());
