// A small Markdown to HTML converter.
const escapeHtml = (s) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));
function inline(text) {
  const codes = [];
  let out = escapeHtml(text).replace(/`([^`]+)`/g, (_, c) => { codes.push(c); return `\0${codes.length - 1}\0`; });
  out = out.replace(/!\[([^\]]*)\]\(([^)\s]+)\)/g, '<img src="$2" alt="$1">')
    .replace(/\[([^\]]+)\]\(([^)\s]+)\)/g, '<a href="$2">$1</a>')
    .replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>").replace(/(^|\W)_(.+?)_(?=\W|$)/g, "$1<em>$2</em>").replace(/\*(.+?)\*/g, "<em>$1</em>");
  return out.replace(/\0(\d+)\0/g, (_, i) => `<code>${codes[i]}</code>`);
}
function markdown(src) {
  const lines = src.split(/\r?\n/), out = [];
  let i = 0;
  const list = (indent) => {
    const m = /^(\s*)([-*]|\d+\.)\s/.exec(lines[i]), tag = /\d/.test(m[2]) ? "ol" : "ul", items = [];
    while (i < lines.length) {
      const k = /^(\s*)([-*]|\d+\.)\s+(.*)$/.exec(lines[i]);
      if (!k || k[1].length < indent) break;
      if (k[1].length > indent) { items[items.length - 1] += list(k[1].length); continue; }
      items.push(inline(k[3])); i++;
    }
    return `<${tag}>${items.map((x) => `<li>${x}</li>`).join("")}</${tag}>`;
  };
  while (i < lines.length) {
    const line = lines[i];
    let m;
    if (!line.trim()) { i++; continue; }
    if ((m = /^(#{1,6})\s+(.*?)\s*#*$/.exec(line))) { out.push(`<h${m[1].length}>${inline(m[2])}</h${m[1].length}>`); i++; }
    else if ((m = /^```(\w*)/.exec(line))) {
      const body = [];
      for (i++; i < lines.length && !lines[i].startsWith("```"); i++) body.push(escapeHtml(lines[i]));
      i++;
      out.push(`<pre><code${m[1] ? ` class="language-${m[1]}"` : ""}>${body.join("\n")}</code></pre>`);
    } else if (/^\s*([-*]|\d+\.)\s/.test(line)) out.push(list(/^\s*/.exec(line)[0].length));
    else if (line.startsWith(">")) { const q = []; while (i < lines.length && lines[i].startsWith(">")) q.push(lines[i++].replace(/^>\s?/, "")); out.push(`<blockquote>${markdown(q.join("\n"))}</blockquote>`); }
    else if (line.includes("|") && /^[\s|:-]+$/.test(lines[i + 1] ?? "")) {
      const cells = (l) => l.trim().replace(/^\||\|$/g, "").split("|").map((c) => inline(c.trim()));
      const head = cells(line); i += 2; const rows = [];
      while (i < lines.length && lines[i].includes("|")) rows.push(cells(lines[i++]));
      out.push(`<table><tr>${head.map((h) => `<th>${h}</th>`).join("")}</tr>${rows.map((r) => `<tr>${r.map((c) => `<td>${c}</td>`).join("")}</tr>`).join("")}</table>`);
    } else { const p = []; while (i < lines.length && lines[i].trim() && !/^(#|```|>|\s*[-*]\s)/.test(lines[i])) p.push(lines[i++]); out.push(`<p>${inline(p.join(" "))}</p>`); }
  }
  return out.join("\n");
}
const doc = "# Title & more #\n\nSome *text* with **bold**, `a < b` and _em_.\nNext [link](http://x.y/z).\n\n- one\n- two\n  - deep\n  1. num\n- three\n\n```js\nif (a < b) {}\n```\n\n> quote\n> - item\n\n| a | b |\n|---|:-:|\n| 1 | `2` |\n";
console.log(markdown(doc));
const long = doc.repeat(400); let n = 0; for (let k = 0; k < 3; k++) n += markdown(long).length; console.log(n);
