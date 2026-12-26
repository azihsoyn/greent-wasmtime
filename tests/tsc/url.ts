import { fileURLToPath, pathToFileURL } from "node:url";

const inputs: [string, string?][] = [
  ["https://User:p%40ss@Example.COM:443/a/./b/../c d?x=1 2&y='#frag ment"], ["http://h"], ["HTTP:\\\\h\\p"], ["  https://a.b/\tc\n "],
  ["//other/x", "https://a.b/c"], ["../../x/", "https://a.b/c/d/e"], ["?q", "https://a.b/c?p#f"], ["#g", "https://a.b/c?p#f"], ["", "https://a.b/c?p#f"], ["/x", "foo://h/a"],
  ["file:///C|/a/../../b"], ["file://localhost/etc"], ["/D:/x", "file:///C:/a"], ["x", "file:///C:/a/b"], ["file:a"],
  ["http://0x7f.1/"], ["http://256.1"], ["http://1.2.3"], ["http://[1:0:0:2:0:0:0:3]/"], ["http://[::ffff:1.2.3.4]:80/"], ["http://[1::2::3]"], ["http://a b/"], ["http://%41b/"], ["http://a:99999"], ["http://u@"],
  ["mailto:a b@c?d e#f"], ["data:text/plain, x #y"], ["foo:/..//a"], ["foo://H/%zz/é😀"], ["blob:https://a.b/id"], ["x"], ["#f", "mailto:x"], ["y", "mailto:x"], ["http://a/%2e%2E/b/%2e"],
];
for (const [u, base] of inputs) {
  try {
    const url = base === undefined ? new URL(u) : new URL(u, base);
    console.log(url.href, url.origin, url.username, url.password, url.host, url.pathname, url.search, url.hash);
  } catch (e) { console.log(u, e instanceof TypeError ? e.message : e); }
}

const u = new URL("https://us:pw@a.b:81/c?d=1&e=2#f");
console.log(u, `${u}`, JSON.stringify({ u }), { deep: { er: { u, p: u.searchParams } } });
u.protocol = "http:"; u.port = "80"; u.hostname = "x.y"; u.username = ""; u.password = ""; u.pathname = "/p q"; u.hash = "";
console.log(u.href);
u.host = "[::1]:9x"; u.search = "?a=b+c&a=%26";
const p: URLSearchParams = u.searchParams;
console.log(u.href, p.getAll("a"), p === u.searchParams);
p.append("z", "é & =");
p.delete("a", "&");
p.set("n", "1");
console.log(u.href, p.size, p.has("z"), p.has("n", "2"), p.get("none"));
p.sort();
for (const [k, v] of p) console.log(k, v);
p.forEach((v, k) => console.log(k + ":" + v));
console.log([...p.keys()], [...p.values()], p, new URLSearchParams());
console.log(new URLSearchParams({ a: "1", b: "2" }).toString(), new URLSearchParams([["a", "1"], ["a", "2"]]).toString(), new URLSearchParams(new Map([["k", "v"]])).toString(), new URLSearchParams("?a&=b&&c==").toString());
console.log(URL.canParse("a:b"), URL.canParse("a"), URL.parse("/x", "http://h")?.href, URL.parse("x"));
console.log(fileURLToPath("file:///a%20b/c.txt"), pathToFileURL("/x y/%#?z/").href);
