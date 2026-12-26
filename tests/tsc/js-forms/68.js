function set(k, v) { this.data = {}; this.data[k] = v; this.size = 1; return this; } function H() { this.set("a", 1); } H.prototype.set = set; const h = new H(); console.log(h.size, h.data, h);
