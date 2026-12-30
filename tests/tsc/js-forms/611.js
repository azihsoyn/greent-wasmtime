const mk = () => new K(); try { mk(); } catch (e) { console.log(e.message); } class K { constructor() { this.a = 1; } } console.log(mk());
