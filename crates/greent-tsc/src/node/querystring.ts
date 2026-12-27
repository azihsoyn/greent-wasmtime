type Values = Record<string, unknown>;

export function escape(s: string): string {
  return encodeURIComponent(s);
}
export function unescape(s: string): string {
  try { return decodeURIComponent(s); } catch { return s; }
}
function shown(x: unknown): string {
  if (typeof x === "string") return escape(x);
  if (typeof x === "number") return Number.isFinite(x) ? escape("" + x) : "";
  return typeof x === "bigint" || typeof x === "boolean" ? "" + x : "";
}
export function stringify(of?: Values | null, separator: string = "&", equals: string = "="): string {
  const out: string[] = [];
  for (const [k, v] of Object.entries(of ?? {})) {
    if (Array.isArray(v)) for (const x of v) out.push(escape(k) + equals + shown(x));
    else out.push(escape(k) + equals + shown(v));
  }
  return out.join(separator);
}
export function parse(s: string, separator: string = "&", equals: string = "="): Record<string, string | string[] | undefined> {
  const out: Record<string, string | string[] | undefined> = Object.create(null);
  if (s === "") return out;
  for (const part of s.split(separator).slice(0, 1000)) {
    if (part === "") continue;
    const at = part.indexOf(equals);
    const k = unescape((at < 0 ? part : part.slice(0, at)).replaceAll("+", " ")), v = at < 0 ? "" : unescape(part.slice(at + equals.length).replaceAll("+", " "));
    const old = out[k];
    if (old === undefined) out[k] = v;
    else if (typeof old === "string") out[k] = [old, v];
    else old.push(v);
  }
  return out;
}
export { stringify as encode, parse as decode };
