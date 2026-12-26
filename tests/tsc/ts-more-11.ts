type Step = () => Step | null; let n = 0; const go: Step = () => ++n < 3 ? go : null; let s: Step | null = go; while (s) s = s(); console.log(n);
