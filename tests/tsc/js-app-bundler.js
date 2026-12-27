'use strict';
// A module bundler in small: scans, resolves, orders and prints modules.
const files = new Map(Object.entries({
  'main.js': "import { add } from './math.js';\nimport log, { level as lv } from './log.js';\nlog(add(1, 2), lv);\n",
  'math.js': "import { id } from './util.js';\nexport function add(a, b) { return id(a) + id(b); }\nexport const zero = 0;\n",
  'log.js': "import './util.js';\nexport default function (...xs) { console.log(...xs); }\nexport let level = 'info';\n",
  'util.js': "import { zero } from './math.js';\nexport const id = x => x || zero;\n",
}));
class ModuleError extends Error { constructor(file, line, why) { super(`${file}:${line}: ${why}`); this.name = 'ModuleError'; Object.assign(this, { file, line }); } }
const importRe = /^import\s+(?:(?:(\w+)\s*,?\s*)?(?:\{([^}]*)\})?\s*from\s+)?'([^']+)';$/;
const exportRe = /^export\s+(default\s+)?(function|const|let|class)\s*(\w*)/;
function* lines(text) { let n = 0; for (const l of text.split('\n')) if (++n && l.trim()) yield [n, l]; }
function scan(file, text) {
  const mod = { file, imports: [], exports: Object.create(null), body: [] };
  for (const [n, line] of lines(text)) {
    let m;
    if ((m = importRe.exec(line))) {
      const [, def, names = '', from] = m;
      const specs = names.split(',').map(s => s.trim()).filter(Boolean).map(s => { const [a, b = a] = s.split(/\s+as\s+/); return { name: a, as: b }; });
      if (def) specs.unshift({ name: 'default', as: def });
      mod.imports.push({ from: from.replace(/^\.\//, ''), specs, line: n });
    } else if ((m = line.match(exportRe))) {
      const name = m[1] ? 'default' : m[3];
      if (name in mod.exports) throw new ModuleError(file, n, `duplicate export ${name}`);
      mod.exports[name] = { kind: m[2], line: n };
      mod.body.push(line.replace(/^export\s+(default\s+)?/, ''));
    } else mod.body.push(line);
  }
  return mod;
}
class Graph {
  #mods = new Map(); order = []; cycles = new Set();
  constructor(read) { this.read = read; }
  load(file, from = null, stack = []) {
    if (stack.includes(file)) { this.cycles.add([...stack.slice(stack.indexOf(file)), file].join(' -> ')); return this.#mods.get(file); }
    if (this.#mods.has(file)) return this.#mods.get(file);
    const text = this.read(file);
    if (text === undefined) throw new ModuleError(from?.file ?? '<entry>', from?.line ?? 0, `cannot find ${file}`);
    const mod = scan(file, text);
    this.#mods.set(file, mod);
    for (const imp of mod.imports) {
      const dep = this.load(imp.from, { file, line: imp.line }, [...stack, file]);
      for (const { name } of imp.specs) if (!(name in dep.exports)) throw new ModuleError(file, imp.line, `${imp.from} has no export ${name}`);
    }
    this.order.push(mod);
    return mod;
  }
  get size() { return this.#mods.size; }
  *[Symbol.iterator]() { yield* this.order; }
}
const g = new Graph(f => files.get(f)); g.load('main.js');
console.log(g.size, [...g].map(m => m.file), [...g.cycles]);
const used = {};
for (const m of g) for (const { from, specs } of m.imports) for (const s of specs) (used[from] ??= new Set()).add(s.name);
console.log(used);
const table = [...g].flatMap(({ file, exports }) => Object.entries(exports).map(([name, { kind, line }]) => ({ file, name, kind, line, used: used[file]?.has(name) ?? false })));
table.sort((a, b) => a.name.localeCompare(b.name) || a.line - b.line);
for (const { file, name, kind, line, used: u } of table) console.log(`${name.padEnd(8)}${kind.padStart(9)} ${file}:${line}${u ? '' : ' (unused)'}`);
files.set('bad.js', "import { nope } from './math.js';"); files.set('dup.js', "export const a = 1;\nexport let a = 2;"); files.set('lost.js', "import x from './gone.js';");
for (const f of ['bad.js', 'dup.js', 'lost.js', 'none.js']) try { new Graph(f => files.get(f)).load(f); } catch (e) { if (!(e instanceof ModuleError)) throw e; console.log(String(e), e.line); }
console.log(JSON.stringify([...g][0], (k, v) => k === 'body' ? v.length : v));
