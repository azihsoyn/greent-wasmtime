let n: string | undefined; const g = (s: string) => s.length; console.log(g(n = "abc"), g((n = "ab")), n); let k: number | null = null; const z: number = (k = 3) + 1; console.log(z, k);
