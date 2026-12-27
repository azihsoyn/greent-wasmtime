// Quotes around keys that need them.
const r: Record<string, number> = {}; r["x'y"] = 1; r['p"q'] = 2; r["tab\t"] = 3; r["t'\t"] = 4; console.log(r); console.log({ r }, [r]);
