// A spreadsheet: formulas, dependencies, cycles, ranges and a text grid.
var Sheet = (function () {
  var FUNCS = { SUM: xs => xs.reduce((a, b) => a + b, 0), MAX: xs => Math.max(...xs), MIN: xs => Math.min.apply(null, xs), AVG: xs => FUNCS.SUM(xs) / xs.length, COUNT: xs => xs.length, IF: ([c, a, b]) => c ? a : b };
  var OPS = { '+': [1, (a, b) => a + b], '-': [1, (a, b) => a - b], '*': [2, (a, b) => a * b], '/': [2, (a, b) => { if (b === 0) throw new CellError('#DIV/0!'); return a / b; }], '^': [3, Math.pow, true], '>': [0, (a, b) => +(a > b)], '<': [0, (a, b) => +(a < b)] };
  function CellError(code) { this.code = code; this.message = 'cell error ' + code; }
  CellError.prototype = Object.create(Error.prototype); CellError.prototype.constructor = CellError; CellError.prototype.name = 'CellError';
  const col = s => [...s].reduce((n, c) => n * 26 + c.charCodeAt(0) - 64, 0);
  const letters = n => { let s = ''; while (n > 0) { const r = (n - 1) % 26; s = String.fromCharCode(65 + r) + s; n = (n - r - 1) / 26; } return s; };
  function* range(a, b) { const [, c1, r1] = /^([A-Z]+)(\d+)$/.exec(a), [, c2, r2] = /^([A-Z]+)(\d+)$/.exec(b); for (let r = +r1; r <= +r2; r++) for (let c = col(c1); c <= col(c2); c++) yield letters(c) + r; }
  function lex(src) { const out = []; const re = /\s*(?:([A-Z]+\d+)(?::([A-Z]+\d+))?|(\d+(?:\.\d+)?)|"([^"]*)"|([A-Z]+)(?=\()|([-+*\/^()<>,]))/gy; let m, at = 0; while (at < src.length) { re.lastIndex = at; if (!(m = re.exec(src))) throw new CellError('#SYNTAX'); at = re.lastIndex; const [, ref, to, num, str, fn, op] = m; out.push(ref ? { t: 'ref', ref, to } : num !== undefined ? { t: 'num', v: +num } : str !== undefined ? { t: 'num', v: str } : fn ? { t: 'fn', fn } : { t: op }); } return out; }
  function parse(toks) {
    let i = 0; const peek = () => toks[i]?.t, eat = t => { if (peek() !== t) throw new CellError('#SYNTAX'); return toks[i++]; };
    function atom() { const k = toks[i++]; switch (k?.t) { case 'num': return () => k.v; case 'ref': return k.to ? get => [...range(k.ref, k.to)].map(get) : get => get(k.ref); case '-': { const a = atom(); return g => -a(g); } case '(': { const e = expr(0); eat(')'); return e; } case 'fn': { eat('('); const args = []; if (peek() !== ')') do args.push(expr(0)); while (peek() === ',' && ++i); eat(')'); const f = FUNCS[k.fn]; if (!f) throw new CellError('#NAME?'); return g => f(args.flatMap(a => a(g))); } default: throw new CellError('#SYNTAX'); } }
    function expr(min) { let l = atom(); for (let o; (o = OPS[peek()]) && o[0] >= min;) { i++; const [p, f, right] = o, a = l, b = expr(right ? p : p + 1); l = g => f(a(g), b(g)); } return l; }
    const e = expr(0); if (i < toks.length) throw new CellError('#SYNTAX'); return e;
  }
  function Sheet(cells) { this.cells = new Map(); this.cache = Object.create(null); this.evals = 0; for (var k in cells) this.set(k, cells[k]); }
  Sheet.prototype.set = function (k, v) { this.cells.set(k, v); this.cache = {}; return this; };
  Sheet.prototype.get = function (k, path) { path = path || []; if (path.indexOf(k) >= 0) throw new CellError('#CYCLE'); if (k in this.cache) return this.cache[k]; var v = this.cells.get(k); if (typeof v === 'string' && v[0] === '=') { this.evals++; const f = parse(lex(v.slice(1))); v = f(r => this.get(r, path.concat(k))); } return this.cache[k] = v === undefined ? 0 : v; };
  Sheet.prototype.show = function (k) { try { var v = this.get(k); return typeof v === 'number' ? String(Math.round(v * 100) / 100) : v; } catch (e) { if (e instanceof CellError) return e.code; throw e; } };
  Sheet.prototype.toString = function () { const at = [...this.cells.keys()].map(k => k.match(/([A-Z]+)(\d+)/)).map(([, c, r]) => [col(c), +r]); const w = Math.max(...at.map(a => a[0])), h = Math.max(...at.map(a => a[1])); const rows = [['', ...Array.from({ length: w }, (_, i) => letters(i + 1))]]; for (let r = 1; r <= h; r++) rows.push([r + '', ...Array.from({ length: w }, (_, c) => { const k = letters(c + 1) + r; return this.cells.has(k) ? this.show(k) : ''; })]); const ws = rows[0].map((_, c) => Math.max(...rows.map(r => r[c].length))); return rows.map(r => r.map((x, c) => x.padStart(ws[c])).join(' | ').trimEnd()).join('\n'); };
  Sheet.CellError = CellError; Sheet.letters = letters; return Sheet;
})();
var s = new Sheet({ A1: 3, A2: 4.5, A3: '=A1*A2-2^3^0', B1: '=SUM(A1:A3)', B2: '=AVG(A1:A3, 10)', B3: '=IF(B1>20, "big", "small")', C1: '=C2', C2: '=C1+1', C3: '=1/(A1-3)', D1: '=NOPE(1)', D2: '=1+', D3: '=-(A1)^2', AA1: 'text' });
console.log(String(s)); console.log(s.evals, Sheet.letters(703), s.show('Z99'));
s.set('A1', 30); console.log(['A3', 'B1', 'B3', 'C3'].map(k => s.show(k)));
try { s.get('C1'); } catch (e) { console.log(e.name, e.message, e instanceof Error, e instanceof Sheet.CellError); }
