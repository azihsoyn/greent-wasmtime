// An INI file and a route table: pieces of text that may be missing.
type Section = { name: string; values: Map<string, string> };
class Ini {
  private sections: Section[] = [];
  constructor(text: string) {
    let current: Section = { name: "", values: new Map() };
    this.sections.push(current);
    for (const line of text.split("\n")) {
      const [, header] = /^\[(.*)\]$/.exec(line.trim()) ?? [];
      if (header !== undefined) {
        current = { name: header, values: new Map() };
        this.sections.push(current);
        continue;
      }
      const [key, value] = line.split("=");
      if (!key.trim()) continue;
      current.values.set(key.trim(), value === undefined ? "true" : value.trim());
    }
  }
  get(path: string): string | undefined {
    const [section, key] = path.includes(".") ? path.split(".") : ["", path];
    return this.sections.find(s => s.name === section)?.values.get(key);
  }
  dump() { return this.sections.map(s => ({ name: s.name, values: Object.fromEntries(s.values) })); }
}
const ini = new Ini("debug\nport = 80\n[db]\nhost = x\nverbose\n\n[empty]");
console.log(ini.get("debug"), ini.get("port"), ini.get("db.host"), ini.get("db.verbose"), ini.get("db.none"), ini.get("no.x"));
console.log(JSON.stringify(ini.dump()));

const parseUrl = (url: string) => {
  const [, scheme, host, port, path] = /^(\w+):\/\/([^:/]+)(?::(\d+))?(\/.*)?$/.exec(url) ?? [];
  return { scheme, host, port, path };
};
for (const u of ["http://a.b:80/x", "http://a.b", "nope"]) {
  const p = parseUrl(u);
  console.log(p, JSON.stringify(p), p.port === undefined, p.path ?? "/");
}

class Router {
  private routes: { method: string; parts: string[]; run: (p: Record<string, string>) => string }[] = [];
  on(route: string, run: (p: Record<string, string>) => string) {
    const [method, path] = route.split(" ");
    this.routes.push({ method, parts: path.split("/"), run });
    return this;
  }
  go(method: string, path: string): string {
    const parts = path.split("/");
    for (const r of this.routes) {
      if (r.method !== method) continue;
      const params: Record<string, string> = {};
      let ok = true;
      for (let i = 0; i < Math.max(parts.length, r.parts.length) && ok; i++) {
        const want = r.parts[i], got = parts[i];
        if (want === got) continue;
        if (want?.endsWith("?")) { params[want.slice(1, -1)] = got; continue; }
        if (want?.startsWith(":") && got) { params[want.slice(1)] = got; continue; }
        ok = false;
      }
      if (ok) return r.run(params);
    }
    return "404";
  }
}
const router = new Router().on("GET /users/:id", p => "user " + p.id).on("GET /files/:dir/:name?", p => `${p.dir}/${p.name}`).on("POST /users", () => "made");
console.log(router.go("GET", "/users/7"), router.go("GET", "/files/a/b"), router.go("GET", "/files/a"), router.go("POST", "/users"), router.go("GET", "/users"));
