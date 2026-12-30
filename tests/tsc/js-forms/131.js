function g() { return globalThis.Buffer; } function f(b) { const B = g(); if (B) return B.from(b).toString("base64"); return "none"; } console.log(f("abc"), typeof g());
