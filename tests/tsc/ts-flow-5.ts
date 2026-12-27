const xs = [{ k: 1, g: 2 }]; console.log([...Map.groupBy(xs, (r) => r.g % 3)].map(([k, v]) => [k, v.length] as [number, number]).sort((a, b) => a[0] - b[0]));
