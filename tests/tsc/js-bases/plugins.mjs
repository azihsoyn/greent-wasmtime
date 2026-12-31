export const upper = () => (Base) => class Upper extends Base { next() { const c = super.next ? super.next() : "?"; return c.toUpperCase(); } };
export default (options) => { const mark = options.mark; return function (Base) { return class extends Base { constructor(o, input) { super(o, input); this.mark = mark; } parse() { return [mark, ...super.parse(), this.mark]; } }; }; };
