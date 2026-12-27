type R = { id: number; g: "x" | "y"; tag?: string }; const r = (n: number) => n % 2; const a: R[] = Array.from({ length: 3 }, (_, id) => ({ id, g: (["x", "y"] as const)[r(id)] })); console.log(a);
