type Schema = { type: "string"; min?: number } | { type: "number"; int?: boolean } | { type: "array"; items: Schema } | { type: "object"; props: Record<string, Schema>; required?: readonly string[] };
function check(s: Schema, v: unknown, at = "$"): string[] {
  switch (s.type) {
    case "string": return typeof v !== "string" ? [`${at}: string`] : v.length < (s.min ?? 0) ? [`${at}: short`] : [];
    case "number": return typeof v !== "number" || (s.int && !Number.isInteger(v)) ? [`${at}: number`] : [];
    case "array": return Array.isArray(v) ? v.flatMap((x, i) => check(s.items, x, `${at}[${i}]`)) : [`${at}: array`];
    case "object": {
      if (typeof v !== "object" || v === null) return [`${at}: object`];
      const o = v as Record<string, unknown>;
      return [...(s.required ?? []).filter((k) => !(k in o)).map((k) => `${at}.${k}: missing`), ...Object.entries(s.props).flatMap(([k, p]) => k in o ? check(p, o[k], `${at}.${k}`) : [])];
    }
  }
}
const s: Schema = { type: "object", required: ["id", "x"], props: { id: { type: "number", int: true }, tags: { type: "array", items: { type: "string", min: 2 } } } };
console.log(check(s, JSON.parse('{"id":1.5,"tags":["ab","c",3]}')), check(s, null), check(s, { id: 1, x: 0 }));
