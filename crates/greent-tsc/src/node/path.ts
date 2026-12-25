import process from "node:process";

export const sep = "/";
export const delimiter = ":";

function parts(path: string, absolute: boolean): string[] {
  const out: string[] = [];
  for (const p of path.split("/")) {
    if (p === "" || p === ".") continue;
    if (p !== "..") out.push(p);
    else if (out.length > 0 && out[out.length - 1] !== "..") out.pop();
    else if (!absolute) out.push("..");
  }
  return out;
}
export function isAbsolute(path: string): boolean { return path.startsWith("/"); }
export function normalize(path: string): string {
  if (path === "") return ".";
  const absolute = isAbsolute(path);
  let out = parts(path, absolute).join("/");
  if (out === "" && !absolute) out = ".";
  if (out !== "" && path.endsWith("/")) out += "/";
  return absolute ? "/" + out : out;
}
export function join(...paths: string[]): string {
  const all = paths.filter((p) => p !== "");
  return all.length === 0 ? "." : normalize(all.join("/"));
}
export function resolve(...paths: string[]): string {
  let all = "";
  for (let i = paths.length - 1; i >= 0 && !isAbsolute(all); i--) if (paths[i] !== "") all = all === "" ? paths[i] : paths[i] + "/" + all;
  if (!isAbsolute(all)) all = process.cwd() + "/" + all;
  return "/" + parts(all, true).join("/");
}
export function relative(from: string, to: string): string {
  const a = parts(resolve(from), true), b = parts(resolve(to), true);
  let i = 0;
  while (i < a.length && i < b.length && a[i] === b[i]) i++;
  const up: string[] = [];
  for (let k = i; k < a.length; k++) up.push("..");
  return up.concat(b.slice(i)).join("/");
}
function trimmed(path: string): string {
  let n = path.length;
  while (n > 1 && path.charAt(n - 1) === "/") n--;
  return path.slice(0, n);
}
export function dirname(path: string): string {
  if (path === "") return ".";
  const p = trimmed(path), at = p.lastIndexOf("/");
  if (at < 0) return ".";
  if (at === 0) return "/";
  return trimmed(p.slice(0, at));
}
export function basename(path: string, suffix?: string): string {
  const p = trimmed(path), name = p === "/" ? "" : p.slice(p.lastIndexOf("/") + 1);
  return suffix !== undefined && suffix !== name && name.endsWith(suffix) ? name.slice(0, name.length - suffix.length) : name;
}
export function extname(path: string): string {
  const name = basename(path), at = name.lastIndexOf(".");
  return at <= 0 || name === ".." ? "" : name.slice(at);
}
export type ParsedPath = { root: string; dir: string; base: string; ext: string; name: string };
export function parse(path: string): ParsedPath {
  const base = basename(path), ext = extname(path), root = isAbsolute(path) ? "/" : "";
  const dir = base === trimmed(path) ? "" : dirname(path);
  return { root, dir, base, ext, name: ext === "" ? base : base.slice(0, base.length - ext.length) };
}
export function format(p: { root?: string; dir?: string; base?: string; ext?: string; name?: string }): string {
  const dir = p.dir ?? p.root ?? "", base = p.base ?? (p.name ?? "") + (p.ext ?? "");
  return dir === "" ? base : dir === p.root ? dir + base : dir + "/" + base;
}
