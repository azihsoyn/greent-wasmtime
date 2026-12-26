{ const re = /(?<y>\d{4})-(?<m>\d\d)/d; const m = re.exec("on 2024-05"); console.log(m.groups.y, m.indices[1], m.indices.groups.m, re.hasIndices, m.indices.length); }
{ const m = /(a)(b)?/d.exec("xa"); console.log(m.indices[0], m.indices[2], m); console.log(m.indices); }
{ const m = /b/.exec("ab"); console.log(m.indices, m); const [s, e] = /b+/d.exec("abbb").indices[0]; console.log(s, e, "abbb".slice(s, e)); }
{ for (const m of "a1b22".matchAll(/\d+/dg)) console.log(m.indices[0], m.index); for (const [a, b] of /(x)(y)/d.exec("xy").indices) console.log(a, b); }
function f(m) { return m.indices[0][1] - m.indices[0][0]; } console.log(f(/a+/d.exec("baaa")), "aXb".match(/X/d).indices[0]); const g = [/q/d.exec("q"), 1]; console.log(g[0].indices[0]);
