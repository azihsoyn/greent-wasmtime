interface Two { a: number; c: string }
const t: Two = { a: 1, c: "x" };
const e = (yes: boolean) => ({ c: "d", ...(yes ? { a: 9 } : t) }); console.log(e(true), e(false));
