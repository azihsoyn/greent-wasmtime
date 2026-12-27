// A template engine: a tokenizer, a parser and a renderer with filters.
var Template = (function () {
  var TOKEN = /\{\{\s*(.*?)\s*\}\}|\{%\s*(.*?)\s*%\}/g;
  function esc(s) { return String(s).replace(/[&<>"']/g, function (c) { return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]; }); }
  var filters = { upper: function (s) { return String(s).toUpperCase(); }, join: function (a, sep) { return a.join(sep || ","); }, date: function (d) { return new Date(d).toISOString().slice(0, 10); }, default: function (v, d) { return v == null || v === "" ? d : v; }, length: function (x) { return x.length; } };
  function parse(src) {
    var root = { type: "root", body: [] }, stack = [root], last = 0, m; TOKEN.lastIndex = 0;
    function add(n) { var top = stack[stack.length - 1]; (top.inElse ? top.orelse : top.body).push(n); return n; }
    while ((m = TOKEN.exec(src)) !== null) {
      if (m.index > last) add({ type: "text", value: src.slice(last, m.index) });
      last = TOKEN.lastIndex;
      if (m[1] !== undefined) { var parts = m[1].split("|").map(function (p) { return p.trim(); }); add({ type: "out", path: parts[0], filters: parts.slice(1).map(function (f) { var i = f.indexOf(":"); return i < 0 ? { name: f, args: [] } : { name: f.slice(0, i), args: f.slice(i + 1).split(",").map(JSON.parse) }; }) }); continue; }
      var words = m[2].split(/\s+/);
      switch (words[0]) {
        case "for": stack.push(add({ type: "for", name: words[1], path: words[3], body: [], orelse: [], inElse: false })); break;
        case "if": stack.push(add({ type: "if", negate: words[1] === "not", path: words[words.length - 1], body: [], orelse: [], inElse: false })); break;
        case "else": stack[stack.length - 1].inElse = true; break;
        case "end": if (stack.length === 1) throw new SyntaxError("unexpected end at " + m.index); stack.pop(); break;
        default: throw new SyntaxError("unknown tag " + words[0]);
      }
    }
    if (last < src.length) add({ type: "text", value: src.slice(last) });
    if (stack.length > 1) throw new SyntaxError("unclosed " + stack.pop().type);
    return root;
  }
  function get(ctx, path) { return path.split(".").reduce(function (o, k) { return o == null ? undefined : o[k]; }, ctx); }
  function render(node, ctx) {
    switch (node.type) {
      case "root": return node.body.map(function (n) { return render(n, ctx); }).join("");
      case "text": return node.value;
      case "out": return esc(node.filters.reduce(function (v, f) { if (!filters[f.name]) throw new Error("no filter " + f.name); return filters[f.name].apply(null, [v].concat(f.args)); }, get(ctx, node.path)));
      case "if": { var on = get(ctx, node.path); on = Array.isArray(on) ? on.length > 0 : !!on; return (on !== node.negate ? node.body : node.orelse).map(function (n) { return render(n, ctx); }).join(""); }
      case "for": { var list = get(ctx, node.path) || []; if (!list.length) return node.orelse.map(function (n) { return render(n, ctx); }).join(""); return list.map(function (item, i) { var inner = Object.create(null); for (var k in ctx) inner[k] = ctx[k]; inner[node.name] = item; inner.loop = { index: i + 1, first: i === 0, last: i === list.length - 1 }; return node.body.map(function (n) { return render(n, inner); }).join(""); }).join(""); }
    }
  }
  function Template(src) { if (!(this instanceof Template)) return new Template(src); this.ast = parse(src); }
  Template.prototype.render = function (ctx) { return render(this.ast, ctx || {}); };
  Template.filter = function (name, f) { filters[name] = f; return Template; };
  return Template;
})();
Template.filter("money", function (n) { return "$" + Number(n).toFixed(2).replace(/\B(?=(\d{3})+(?!\d))/g, ","); });
var t = new Template("<h1>{{ title | upper }}</h1>\n{% if items %}{% for it in items %}{{ loop.index }}. {{ it.name }}: {{ it.price | money }}{% if it.tags %} [{{ it.tags | join:\"/\" }}]{% end %}{% if not loop.last %};\n{% end %}{% end %}{% else %}none{% end %}\n{{ user.name | default:\"guest\" }} {{ when | date }}");
console.log(t.render({ title: "a <b> & c", items: [{ name: "Pen", price: 1234.5, tags: ["x", "y"] }, { name: "Cup", price: 3 }], when: 0 }));
console.log(Template("{% for x in xs %}{{x}}{% else %}empty{% end %}").render({ xs: [] }), t.ast.body.length);
["{% if a %}", "{% end %}", "{% zap %}"].forEach(function (s) { try { new Template(s); console.log("no error"); } catch (e) { console.log(e.name + ": " + e.message); } });
