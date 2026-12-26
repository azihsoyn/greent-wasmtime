const each = async <R,>(n: number, f: (from: number) => R): Promise<R[]> => [f(n)]; const u = new Uint8Array(2); each(2, (a) => { u[0] = a; }).then((x) => console.log(x.length, u)); 
