class Btn { n = 0; label: string; constructor(label: string) { this.label = label; this.click = this.click.bind(this); this.add = this.add.bind(this); } click() { return ++this.n; } add(by = 1, ...more: number[]) { this.n += by + more.length; return this; } }
class Big extends Btn { size = 3; constructor() { super("big"); } twice() { this.click(); return this.click(); } }
const { click, add } = new Btn("a"); click(); console.log(click(), add(2, 1, 1).n, add().n); const b = new Big(); console.log(b.twice(), b.click === b.click, b);
