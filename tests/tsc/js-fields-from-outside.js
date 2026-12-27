// Fields that are only stored from outside of the class, and methods replaced by name.
{
  class C { constructor(n) { this.n = n; } mk(n) { return new C(n); } command(na) { const cmd = this.mk(na); cmd.ex = null; return cmd; } } console.log(new C("t").command("s").n);
}
{
  class C { constructor(n) { this.n = n; } mk(n) { return new C(n); } command(na, o) { const cmd = this.mk(na); cmd.ex = o || null; return cmd; } } console.log(new C("t").command("s"));
}
{
  class C { constructor(n) { this.n = n; this.cs = []; } mk(n) { return new C(n); } command(na, o) { const cmd = this.mk(na); this.cs.push(cmd); cmd.ex = o || null; return cmd; } } console.log(new C("t").command("s").n);
}
{
  class C { constructor(n) { this.n = n; this.p = null; } mk(n) { return new C(n); } command(na, o) { const cmd = this.mk(na); cmd.p = this; cmd.ex = o || null; return cmd; } } console.log(new C("t").command("s").n);
}
{
  class C { constructor(n) { this.n = n; } mk(n) { return new C(n); } command(na, a) { const [, name] = na.match(/(.)(.)/); const cmd = this.mk(name); cmd.ex = 1; return cmd; } } console.log(new C("t").command("sx").n);
}
{
  class C { constructor(n) { this.n = n; } desc(s) { this.t = s; return this; } mk(n) { return new C(n); } command(na, a) { const cmd = this.mk(na); if (a) cmd.desc(a); cmd.ex = 1; if (a) return this; return cmd; } } console.log(new C("t").command("sx").n);
}
{
  class C { constructor(n) { this.n = n; } command(na, a, e) { let d = a; if (typeof d === "object") d = null; return na + (d || "") + (e || ""); } } const c = new C(1);
  console.log(c.command("x"));
  const k = ["command", "zz"];
  const old = c.command;
  c[k[0]] = function (n) { return "new" + n; };
  console.log(c.command("y"), new C(2).command("z"), new C(3).command("z", "q", "r"));
}
{
  class C { constructor(n) { this.n = n; this.d = null; this.h = false; this.p = null; this.cs = []; } mk(n) { return new C(n); } desc(s) { this.t = s; return this; } command(na, a, e) { let desc = a; let opts = e; if (typeof desc === 'object' && desc !== null) { opts = desc; desc = null; } opts = opts || {}; const [, name, args] = na.match(/([^ ]+) *(.*)/); const cmd = this.mk(name); if (desc) { cmd.desc(desc); } if (opts.isDefault) this.d = cmd.n; cmd.h = !!(opts.noHelp || opts.hidden); cmd.ex = opts.executableFile || null; this.cs.push(cmd); cmd.p = this; if (desc) return this; return cmd; } } const p = new C("t");
  console.log(p.command("sub <x>").n, p.cs.length);
}
{
  class C { constructor(n) { this.n = n; } command(na, a, e) { let desc = a; let opts = e; if (typeof desc === 'object' && desc !== null) { opts = desc; desc = null; } opts = opts || {}; return [desc, opts.x]; } } const p = new C("t");
  console.log(p.command("sub <x>"), p.command("a", { x: 1 }));
}
{
  const f = (na) => { const [, name, args] = na.match(/([^ ]+) *(.*)/); return name + "|" + args; };
  console.log(f("sub <x>"));
}
{
  class C { constructor(n) { this.n = n; } command(na, a, e) { let d = a; let o = e; if (typeof d === "object" && d !== null) { o = d; d = null; } o = o || {}; return na + (d || "") + (o.x || ""); } } const c = new C(1);
  const k = ["command", "zz"];
  c[k[0]] = function (n) { return "new" + n; };
  console.log(c.command("y"), new C(2).command("z"));
}
{
  class C { constructor(n) { this.n = n; } command(na, a, e) { let d = a; let o = e; if (typeof d === "object" && d !== null) { o = d; d = null; } o = o || {}; return na + (d || "") + (o.x || ""); } } const c = new C(1);
  const l = [c];
  console.log(l[0].command("y"), c.command("z", { x: 1 }), l[0].command("z", "k", { x: 2 }));
}
{
  class C { command(na, e) { let o = e; o = o || {}; return na + (o.x || ""); } } const c = new C();
  const k = ["command", "zz"];
  c[k[0]] = function (n) { return "new" + n; };
  console.log(c.command("y"), new C().command("z"));
}
{
  class C { command(na, e) { let o = e; o = o || {}; return na + (o.x || ""); } } const c = new C();
  const k = ["command", "zz"];
  c[k[0]] = function (n) { return "new" + n; };
  console.log(c.command("y"), new C().command("z", undefined));
}
{
  class C { command(na, e) { e = e || {}; return na + (e.x || ""); } } const c = new C();
  const k = ["command", "zz"];
  c[k[0]] = function (n) { return "new" + n; };
  console.log(c.command("y"), new C().command("z"));
}
{
  class C { command(na, e) { let o = e; return na + (o || ""); } } const c = new C();
  const k = ["command", "zz"];
  c[k[0]] = function (n) { return "new" + n; };
  console.log(c.command("y"), new C().command("z"));
}
