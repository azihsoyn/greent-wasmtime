export const Tag = (t) => class extends Error { constructor(m) { super(m); this.t = t; } }; export class U extends Tag("u") { }
