class S { static one; constructor() { if (S.one) return S.one; S.one = this; this.t = 0; } hit() { return ++this.t; } } new S().hit();
console.log(new S().hit(), new S() === new S());
